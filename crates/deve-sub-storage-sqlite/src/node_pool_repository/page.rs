use deve_sub_domain::source::NodePoolPage;
use deve_sub_domain::{NodeFilter, NodePoolEntry, SourceError};
use deve_sub_kernel::NodeId;
use sqlx::{FromRow, QueryBuilder, Sqlite};

use super::{SqliteNodePoolRepository, to_json};
use crate::node_row::{NodeRow, SECURITY_BLOCKED, qualified_node_columns};

const MAX_NODE_PAGE_SIZE: u32 = 10_000;

impl SqliteNodePoolRepository {
    pub(super) async fn read_nodes(
        &self,
        filter: &NodeFilter,
        cursor: Option<NodeId>,
        limit: u32,
    ) -> Result<Vec<NodePoolEntry>, SourceError> {
        let rows = list_query(filter, cursor, limit.min(MAX_NODE_PAGE_SIZE))?
            .build_query_as::<NodeRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(|error| SourceError::Storage(error.to_string()))?;
        rows.iter()
            .map(|row| row.to_pool_entry(self.master_key.as_deref()))
            .collect()
    }

    pub(super) async fn read_node_page(
        &self,
        filter: &NodeFilter,
        cursor: Option<NodeId>,
        limit: u32,
    ) -> Result<NodePoolPage, SourceError> {
        let limit = limit.clamp(1, MAX_NODE_PAGE_SIZE);
        let mut remaining = limit;
        let rows = list_query(filter, cursor, limit + 1)?
            .build()
            .try_map(move |row| {
                // Keep only a marker for the extra row. Its fields belong to
                // the next page and may fail decoding when that page is read.
                if remaining == 0 {
                    return Ok(None);
                }
                remaining -= 1;
                NodeRow::from_row(&row).map(Some)
            })
            .fetch_all(&self.pool)
            .await
            .map_err(|error| SourceError::Storage(error.to_string()))?;
        let has_more = rows.last().is_some_and(Option::is_none);
        let entries = rows
            .iter()
            .flatten()
            .map(|row| row.to_pool_entry(self.master_key.as_deref()))
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor = if has_more {
            entries.last().map(|entry| entry.node.id)
        } else {
            None
        };
        Ok(NodePoolPage {
            entries,
            next_cursor,
        })
    }
}

fn list_query(
    filter: &NodeFilter,
    cursor: Option<NodeId>,
    limit: u32,
) -> Result<QueryBuilder<Sqlite>, SourceError> {
    let mut query = QueryBuilder::new(format!(
        "SELECT {} FROM nodes n \
         LEFT JOIN node_overrides o ON o.node_id = n.id WHERE 1=1",
        qualified_node_columns()
    ));
    if let Some(protocol) = &filter.protocol {
        query
            .push(" AND n.protocol_kind = ")
            .push_bind(to_json(protocol)?);
    }
    if let Some(region) = &filter.region {
        query
            .push(" AND COALESCE(o.region, n.region) = ")
            .push_bind(region.clone());
    }
    if !filter.include_missing {
        query.push(" AND n.missing_from_source = 0");
    }
    if !filter.include_inactive {
        query.push(format!(" AND NOT ({SECURITY_BLOCKED})"));
        query.push(
            " AND n.status != 'unsupported' AND COALESCE(o.enabled, n.status = 'active') = 1",
        );
    }
    if let Some(cursor) = cursor {
        query.push(" AND n.id > ").push_bind(cursor.to_string());
    }
    query
        .push(" ORDER BY n.id ASC LIMIT ")
        .push_bind(i64::from(limit));
    Ok(query)
}
