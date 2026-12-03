//! Row mapping helpers for the `nodes` table.
//!
//! [`NodeRow`] is the sqlx row type shared by `list_nodes` and `get_node`.
//! [`NODE_COLUMNS`] is the shared column list with a COALESCE for
//! `source_label` that prefers the persisted column value and falls back to
//! the `node_source_bindings` JOIN for source-bound nodes whose
//! `source_label` column is empty.

use deve_sub_domain::{
    Host, Node, NodeOverride, NodePoolEntry, NodeSource, RegionAssignment, RegionMethod,
    SourceError, Tag,
};
use deve_sub_kernel::{NodeId, NodeOverrideId};
use deve_sub_security::{MasterKey, envelope};

use crate::timestamp::parse_ts;

/// Deserialize a JSON string into `T`, mapping errors to [`SourceError`].
fn from_json<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, SourceError> {
    serde_json::from_str(s).map_err(|e| SourceError::Storage(format!("json decode error: {e}")))
}

/// Deserialize an optional JSON column (`None` or NULL → `None`).
fn from_json_opt<T: serde::de::DeserializeOwned>(
    s: Option<&str>,
) -> Result<Option<T>, SourceError> {
    s.map(from_json).transpose()
}

/// Decrypt a required encrypted column. Errors if no key is set or the
/// encrypted column is NULL (data was written without a master key).
fn open_field(
    key: Option<&MasterKey>,
    context: &[u8],
    encrypted: &Option<String>,
) -> Result<String, SourceError> {
    match (key, encrypted) {
        (Some(k), Some(env)) => {
            let bytes = envelope::open(k.as_bytes(), context, env)
                .map_err(|e| SourceError::Storage(format!("decryption failed: {e}")))?;
            String::from_utf8(bytes)
                .map_err(|e| SourceError::Storage(format!("decrypted value is not UTF-8: {e}")))
        }
        (Some(_), None) => Err(SourceError::Storage(
            "encrypted column is NULL — data was written without a master key".to_owned(),
        )),
        (None, _) => Err(SourceError::Storage(
            "no master key — cannot decrypt sensitive column".to_owned(),
        )),
    }
}

/// Decrypt an optional encrypted column. Returns `None` if the encrypted
/// column is NULL; errors if a key is set but decryption fails, or if no
/// key is set and the column is non-NULL.
fn open_field_opt(
    key: Option<&MasterKey>,
    context: &[u8],
    encrypted: &Option<String>,
) -> Result<Option<String>, SourceError> {
    match (key, encrypted) {
        (Some(k), Some(env)) => {
            let bytes = envelope::open(k.as_bytes(), context, env)
                .map_err(|e| SourceError::Storage(format!("decryption failed: {e}")))?;
            let s = String::from_utf8(bytes)
                .map_err(|e| SourceError::Storage(format!("decrypted value is not UTF-8: {e}")))?;
            Ok(Some(s))
        }
        (Some(_), None) => Ok(None),
        (None, Some(_)) => Err(SourceError::Storage(
            "no master key — cannot decrypt sensitive column".to_owned(),
        )),
        (None, None) => Ok(None),
    }
}

/// HKDF/AAD context labels for node columns.
const CTX_PROTOCOL_CONFIG: &[u8] = b"nodes.protocol_config_json";
const CTX_AUTHENTICATION: &[u8] = b"nodes.authentication_json";
const CTX_TLS: &[u8] = b"nodes.tls_json";
const CTX_TRANSPORT: &[u8] = b"nodes.transport_json";
const CTX_OBFUSCATION: &[u8] = b"nodes.obfuscation_json";
const CTX_EXTRAS: &[u8] = b"nodes.extras_json";

/// Raw row from the `nodes` table plus a COALESCE for the source label.
#[derive(Clone, sqlx::FromRow)]
pub(crate) struct NodeRow {
    id: String,
    display_name: String,
    protocol_kind: String,
    host: String,
    port: i64,
    protocol_config_json_encrypted: Option<String>,
    authentication_json_encrypted: Option<String>,
    tls_json_encrypted: Option<String>,
    transport_json_encrypted: Option<String>,
    udp_capability: Option<String>,
    multiplex_json: Option<String>,
    obfuscation_json_encrypted: Option<String>,
    congestion_json: Option<String>,
    region: Option<String>,
    chain_json: Option<String>,
    extras_json_encrypted: Option<String>,
    imported_at: String,
    revision: i64,
    status: String,
    missing_from_source: i64,
    #[sqlx(default)]
    chain_security: i64,
    created_at: String,
    source_label: Option<String>,
    override_id: Option<String>,
    override_display_name: Option<String>,
    override_region: Option<String>,
    override_enabled: Option<i64>,
    override_sni: Option<String>,
    override_skip_cert_verify: Option<i64>,
    override_fingerprint: Option<String>,
    override_sort_order: Option<i64>,
    tags_json: Option<String>,
}

impl NodeRow {
    /// Read persisted base security fields without applying user overrides.
    pub(crate) fn base_node(&self, key: &MasterKey) -> Result<Node, SourceError> {
        let mut raw = self.clone();
        raw.override_id = None;
        raw.override_display_name = None;
        raw.override_region = None;
        raw.override_enabled = None;
        raw.override_sni = None;
        raw.override_skip_cert_verify = None;
        raw.override_fingerprint = None;
        raw.override_sort_order = None;
        Ok(raw.to_pool_entry(Some(key))?.node)
    }

    /// Reconstruct a full [`NodePoolEntry`] from the denormalized row.
    ///
    /// Effective field resolution applies the [`NodeOverride`] (if present)
    /// on top of the parsed node: `display_name` and `region` fall back to
    /// the override value when set, and `is_active` is forced by
    /// `override_enabled` when `Some` (NODE-004). Tags are parsed from the
    /// `tags_json` JSON array produced by the `json_group_array` subquery.
    pub(crate) fn to_pool_entry(
        &self,
        key: Option<&MasterKey>,
    ) -> Result<NodePoolEntry, SourceError> {
        let security_quarantined = match self.chain_security {
            0 => false,
            1 => true,
            _ => {
                return Err(SourceError::Storage(
                    "invalid stored chain dependency".to_owned(),
                ));
            }
        };
        let node_id = NodeId::parse(&self.id).map_err(|e| SourceError::Storage(e.to_string()))?;

        let override_info = match &self.override_id {
            Some(id_str) => Some(NodeOverride {
                id: NodeOverrideId::parse(id_str)
                    .map_err(|e| SourceError::Storage(e.to_string()))?,
                node_id,
                display_name: self.override_display_name.clone(),
                region: self.override_region.clone(),
                enabled: self.override_enabled.map(|e| e != 0),
                sni: self.override_sni.clone(),
                skip_cert_verify: self.override_skip_cert_verify.map(|e| e != 0),
                fingerprint: self.override_fingerprint.clone(),
                sort_order: self.override_sort_order.unwrap_or(0),
            }),
            None => None,
        };

        let effective_display_name = self
            .override_display_name
            .clone()
            .unwrap_or_else(|| self.display_name.clone());

        // WHY: an override region switches the method to Manual (NODE-006);
        // absent an override, the method stays Auto with the persisted value.
        let region = if self.override_region.is_some() {
            RegionAssignment {
                method: RegionMethod::Manual,
                value: self.override_region.clone(),
            }
        } else {
            RegionAssignment {
                method: RegionMethod::Auto,
                value: self.region.clone(),
            }
        };

        let tags: Vec<Tag> = from_json_opt(self.tags_json.as_deref())?.unwrap_or_default();

        let config_json = open_field(
            key,
            CTX_PROTOCOL_CONFIG,
            &self.protocol_config_json_encrypted,
        )?;
        let auth_json = open_field(key, CTX_AUTHENTICATION, &self.authentication_json_encrypted)?;
        let tls_json = open_field_opt(key, CTX_TLS, &self.tls_json_encrypted)?;
        let transport_json = open_field_opt(key, CTX_TRANSPORT, &self.transport_json_encrypted)?;
        let obfuscation_json =
            open_field_opt(key, CTX_OBFUSCATION, &self.obfuscation_json_encrypted)?;
        let extras_json = open_field(key, CTX_EXTRAS, &self.extras_json_encrypted)?;

        let mut node = Node {
            id: node_id,
            display_name: effective_display_name,
            protocol: from_json(&self.protocol_kind)?,
            config: from_json(&config_json)?,
            endpoint: deve_sub_domain::Endpoint {
                host: Host::parse_uri_host(&self.host),
                port: u16::try_from(self.port)
                    .map_err(|_| SourceError::Storage("port out of range".to_owned()))?,
            },
            authentication: from_json(&auth_json)?,
            transport: from_json_opt(transport_json.as_deref())?,
            tls: from_json_opt(tls_json.as_deref())?,
            udp: self
                .udp_capability
                .as_deref()
                .map(from_json)
                .transpose()?
                .unwrap_or_default(),
            multiplex: from_json_opt(self.multiplex_json.as_deref())?,
            obfuscation: from_json_opt(obfuscation_json.as_deref())?,
            congestion: from_json_opt(self.congestion_json.as_deref())?,
            chain: from_json_opt(self.chain_json.as_deref())?,
            source: NodeSource {
                source_label: self.source_label.clone().unwrap_or_default(),
                raw_uri: None,
                imported_at: parse_ts(&self.imported_at).map_err(SourceError::Storage)?,
            },
            tags: Vec::new(),
            region,
            extras: from_json(&extras_json)?,
        };

        // WHY: NodeOverride carries TLS-bearing fields (sni, skip_cert_verify,
        // fingerprint) that the domain contract promises to graft onto the
        // effective node at read time (see `node_override.rs` and
        // `source/ports.rs`: "the effective node is
        // `parsed_node.apply_override(override)`"). Without this graft, a
        // `skip_cert_verify=Some(false)` hardening override is silently dropped
        // and the emitter inherits the upstream source's insecure setting,
        // which is a security-relevant regression (AGENTS.md §"Data and
        // security"; ADR-0005 three-state cert verify). Only fields present in
        // the override replace the parsed value; absent fields fall back to the
        // parsed node's value, matching the documented override semantics.
        // Overrides are applied only when the node already has a TLS config,
        // because creating a TLS config from scratch would change the node's
        // security posture (enabling TLS where the parser found none).
        if let Some(tls) = node.tls.as_mut() {
            if let Some(sni) = &self.override_sni {
                tls.server_name = Some(sni.clone());
            }
            if let Some(skip) = self.override_skip_cert_verify {
                tls.skip_cert_verify = Some(skip != 0);
            }
            if let Some(fp) = &self.override_fingerprint {
                tls.client_fingerprint = Some(fp.clone());
            }
        }

        // WHY: override_enabled=Some forces active/inactive; None keeps the
        // node's natural status (NODE-004).
        let is_active = !security_quarantined
            && !matches!(node.config, deve_sub_domain::ProtocolConfig::Unsupported(_))
            && self
                .override_enabled
                .map_or(self.status == "active", |e| e != 0);

        Ok(NodePoolEntry {
            node,
            missing_from_source: self.missing_from_source != 0,
            is_active,
            security_quarantined,
            revision: u64::try_from(self.revision)
                .map_err(|_| SourceError::Storage("revision out of range".to_owned()))?,
            created_at: parse_ts(&self.created_at).map_err(SourceError::Storage)?,
            override_info,
            tags,
        })
    }
}

/// Column list for node queries, shared by `list_nodes` and `get_node`.
///
/// WHY: `source_label` uses COALESCE to prefer the persisted column value
/// (set to `"manual"` for manually-imported nodes) and fall back to the
/// `node_source_bindings` JOIN for source-bound nodes whose `source_label`
/// column is empty (e.g. pre-migration rows or nodes inserted via reconcile
/// where the protocol parser leaves `source_label` empty).
pub(crate) const NODE_COLUMNS: &str = "n.id, n.display_name, n.protocol_kind, n.host, n.port, \
     n.protocol_config_json_encrypted, \
     n.authentication_json_encrypted, \
     n.tls_json_encrypted, \
     n.transport_json_encrypted, \
     n.udp_capability, n.multiplex_json, \
     n.obfuscation_json_encrypted, \
     n.congestion_json, n.region, n.chain_json, \
     n.extras_json_encrypted, \
     n.imported_at, n.revision, n.status, \
     n.missing_from_source, n.created_at, \
     COALESCE(NULLIF(n.source_label, ''), \
      (SELECT s.name FROM node_source_bindings b \
       JOIN sources s ON s.id = b.source_id \
       WHERE b.node_id = n.id ORDER BY b.source_id LIMIT 1)) AS source_label, \
     o.id AS override_id, o.display_name AS override_display_name, o.region AS override_region, \
     o.enabled AS override_enabled, o.sni AS override_sni, o.skip_cert_verify AS override_skip_cert_verify, \
     o.fingerprint AS override_fingerprint, o.sort_order AS override_sort_order, \
     (SELECT json_group_array(json_object('id', t.id, 'name', t.name, 'color', t.color)) \
      FROM node_tags nt JOIN tags t ON t.id = nt.tag_id WHERE nt.node_id = n.id) AS tags_json";

/// Chain eligibility includes the owner and its transitive dependencies:
/// 0 is eligible, 1 is explicitly quarantined, and 2 is unreadable.
/// Guard JSON expansion so a damaged lookahead row cannot abort a valid page.
/// The aggregate retains invalid elements and missing hops even if expansion stops there.
pub(crate) const CHAIN_SECURITY: &str = "(
    WITH RECURSIVE dependencies(id) AS (
        SELECT n.id
        UNION
        SELECT item.value FROM dependencies d
        JOIN nodes parent ON parent.id = d.id
        JOIN json_each(CASE WHEN json_valid(parent.chain_json)
                            THEN parent.chain_json ELSE '[]' END) item
        WHERE item.type = 'text'
    )
    SELECT MAX(CASE
        WHEN hop.chain_json IS NOT NULL AND
             CASE WHEN json_valid(hop.chain_json)
                  THEN json_type(hop.chain_json) <> 'array' ELSE 1 END
            THEN 2
        WHEN EXISTS (
            SELECT 1 FROM json_each(hop.chain_json) link
            LEFT JOIN nodes target ON target.id = link.value
            WHERE link.type <> 'text' OR target.id IS NULL
        ) THEN 2
        WHEN recovery.state = 'quarantined' THEN 1
        ELSE 0 END)
    FROM dependencies d
    JOIN nodes hop ON hop.id = d.id
    LEFT JOIN node_security_recovery recovery ON recovery.node_id = d.id
)";

pub(crate) fn qualified_node_columns() -> String {
    format!("{NODE_COLUMNS}, {CHAIN_SECURITY} AS chain_security")
}
