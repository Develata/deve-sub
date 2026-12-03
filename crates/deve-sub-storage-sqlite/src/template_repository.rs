//! SQLite implementation of [`TemplateRepository`].
//!
//! Converts between domain [`SubscriptionTemplate`] objects and SQLite rows.
//! Timestamps are stored as RFC 3339 strings, matching the `strftime` default
//! in migration 0007. See ADR-0002 for the storage Port decision.

use async_trait::async_trait;
use deve_sub_domain::template::TemplatePage;
use deve_sub_domain::{SubscriptionTemplate, TemplateError, TemplateRepository, TemplateVersion};
use deve_sub_kernel::TemplateId;
use sqlx::sqlite::SqlitePool;
use sqlx::{FromRow, QueryBuilder, Sqlite};

use crate::timestamp::{format_ts, parse_ts};

/// SQLite-backed template repository.
pub struct SqliteTemplateRepository {
    pool: SqlitePool,
}

impl SqliteTemplateRepository {
    /// Create a new repository backed by the given connection pool.
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// Internal row representation for `sqlx::FromRow`.
#[derive(sqlx::FromRow)]
struct TemplateRow {
    id: String,
    name: String,
    description: String,
    active_version_id: Option<String>,
    active_version: i64,
    created_at: String,
    updated_at: String,
}

impl TemplateRow {
    fn to_domain(&self) -> Result<SubscriptionTemplate, TemplateError> {
        let active_version_id = self
            .active_version_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(deve_sub_kernel::TemplateVersionId::parse)
            .transpose()
            .map_err(|e| TemplateError::Storage(e.to_string()))?;
        Ok(SubscriptionTemplate {
            id: TemplateId::parse(&self.id).map_err(|e| TemplateError::Storage(e.to_string()))?,
            name: self.name.clone(),
            description: self.description.clone(),
            active_version_id,
            active_version: u64::try_from(self.active_version)
                .map_err(|_| TemplateError::Storage("negative active_version".to_owned()))?,
            created_at: parse_ts(&self.created_at).map_err(TemplateError::Storage)?,
            updated_at: parse_ts(&self.updated_at).map_err(TemplateError::Storage)?,
        })
    }
}

#[async_trait]
impl TemplateRepository for SqliteTemplateRepository {
    async fn create(&self, template: &SubscriptionTemplate) -> Result<(), TemplateError> {
        let created_at = format_ts(template.created_at).map_err(TemplateError::Storage)?;
        let updated_at = format_ts(template.updated_at).map_err(TemplateError::Storage)?;
        let active_version_id = template
            .active_version_id
            .map(|id| id.to_string())
            .unwrap_or_default();

        sqlx::query(
            "INSERT INTO templates (id, name, description, active_version_id, active_version, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(template.id.to_string())
        .bind(&template.name)
        .bind(&template.description)
        .bind(&active_version_id)
        .bind(template.active_version as i64)
        .bind(created_at)
        .bind(updated_at)
        .execute(&self.pool)
        .await
        .map_err(|e| {
                        if crate::error_classify::is_unique_violation(&e) {
                TemplateError::NameExists
                } else {
                TemplateError::Storage(e.to_string())
                }
        })?;
        Ok(())
    }

    async fn create_with_version(
        &self,
        template: &SubscriptionTemplate,
        version: &TemplateVersion,
    ) -> Result<(), TemplateError> {
        // WHY: insert-template + insert-version-1 must be one transaction so a
        // failure between them cannot leave an orphaned template with no
        // version (P1-2 A3).
        let template_created_at = format_ts(template.created_at).map_err(TemplateError::Storage)?;
        let template_updated_at = format_ts(template.updated_at).map_err(TemplateError::Storage)?;
        let active_version_id = template
            .active_version_id
            .map(|id| id.to_string())
            .unwrap_or_default();
        let version_created_at = format_ts(version.created_at).map_err(TemplateError::Storage)?;
        let spec_json = serde_json::to_string(&version.spec)
            .map_err(|e| TemplateError::Storage(format!("spec serialize: {e}")))?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| TemplateError::Storage(e.to_string()))?;

        sqlx::query(
            "INSERT INTO templates (id, name, description, active_version_id, active_version, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(template.id.to_string())
        .bind(&template.name)
        .bind(&template.description)
        .bind(&active_version_id)
        .bind(template.active_version as i64)
        .bind(&template_created_at)
        .bind(&template_updated_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
                        if crate::error_classify::is_unique_violation(&e) {
                TemplateError::NameExists
                } else {
                TemplateError::Storage(e.to_string())
                }
        })?;

        sqlx::query(
            "INSERT INTO template_versions (id, template_id, version, spec_json, spec_yaml, is_active, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(version.id.to_string())
        .bind(version.template_id.to_string())
        .bind(version.version as i64)
        .bind(&spec_json)
        .bind(&version.spec_yaml)
        .bind(version.is_active as i64)
        .bind(&version_created_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| TemplateError::Storage(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| TemplateError::Storage(e.to_string()))?;
        Ok(())
    }

    async fn update_with_version(
        &self,
        template: &SubscriptionTemplate,
        version: &TemplateVersion,
    ) -> Result<u64, TemplateError> {
        // WHY: deactivate-old-version + insert-new-version + update-template
        // must be one transaction so a failure between any two steps cannot
        // leave the template pointing to a non-existent active version, or a
        // new version that the template aggregate does not reference (P1-2 A3).
        let template_updated_at = format_ts(template.updated_at).map_err(TemplateError::Storage)?;
        let active_version_id = template
            .active_version_id
            .map(|id| id.to_string())
            .unwrap_or_default();
        let version_created_at = format_ts(version.created_at).map_err(TemplateError::Storage)?;
        let spec_json = serde_json::to_string(&version.spec)
            .map_err(|e| TemplateError::Storage(format!("spec serialize: {e}")))?;

        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|e| TemplateError::Storage(e.to_string()))?;

        // The allocator must use all history, not the active (possibly rolled
        // back) version. Holding the write lock also serializes concurrent saves.
        let next_version: i64 = sqlx::query_scalar(
            "SELECT (SELECT COALESCE(MAX(version), 0) + 1 FROM template_versions WHERE template_id = templates.id) FROM templates WHERE id = ?",
        )
        .bind(template.id.to_string())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TemplateError::Storage(e.to_string()))?
        .ok_or(TemplateError::TemplateNotFound)?;

        sqlx::query(
            "UPDATE template_versions SET is_active = 0 WHERE template_id = ? AND is_active = 1",
        )
        .bind(version.template_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| TemplateError::Storage(e.to_string()))?;

        sqlx::query(
            "INSERT INTO template_versions (id, template_id, version, spec_json, spec_yaml, is_active, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(version.id.to_string())
        .bind(version.template_id.to_string())
        .bind(next_version)
        .bind(&spec_json)
        .bind(&version.spec_yaml)
        .bind(version.is_active as i64)
        .bind(&version_created_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| TemplateError::Storage(e.to_string()))?;

        let result = sqlx::query(
            "UPDATE templates SET \
                name = ?, \
                description = ?, \
                active_version_id = ?, \
                active_version = ?, \
                updated_at = ? \
              WHERE id = ?",
        )
        .bind(&template.name)
        .bind(&template.description)
        .bind(&active_version_id)
        .bind(next_version)
        .bind(&template_updated_at)
        .bind(template.id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if crate::error_classify::is_unique_violation(&e) {
                TemplateError::NameExists
            } else {
                TemplateError::Storage(e.to_string())
            }
        })?;
        if result.rows_affected() == 0 {
            return Err(TemplateError::TemplateNotFound);
        }

        tx.commit()
            .await
            .map_err(|e| TemplateError::Storage(e.to_string()))?;
        u64::try_from(next_version)
            .map_err(|_| TemplateError::Storage("invalid allocated version".into()))
    }

    async fn find_by_id(
        &self,
        id: TemplateId,
    ) -> Result<Option<SubscriptionTemplate>, TemplateError> {
        let row: Option<TemplateRow> = sqlx::query_as(
            "SELECT id, name, description, active_version_id, active_version, created_at, updated_at \
             FROM templates WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| TemplateError::Storage(e.to_string()))?;
        row.map(|r| r.to_domain()).transpose()
    }

    async fn find_by_name(
        &self,
        name: &str,
    ) -> Result<Option<SubscriptionTemplate>, TemplateError> {
        let row: Option<TemplateRow> = sqlx::query_as(
            "SELECT id, name, description, active_version_id, active_version, created_at, updated_at \
             FROM templates WHERE name = ?",
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| TemplateError::Storage(e.to_string()))?;
        row.map(|r| r.to_domain()).transpose()
    }

    async fn list(
        &self,
        cursor: Option<TemplateId>,
        limit: u32,
    ) -> Result<TemplatePage, TemplateError> {
        let limit = limit.min(100);
        let mut query = QueryBuilder::<Sqlite>::new(
            "SELECT id, name, description, active_version_id, active_version, created_at, updated_at FROM templates",
        );
        if let Some(cursor) = cursor {
            query.push(" WHERE id > ").push_bind(cursor.to_string());
        }
        query
            .push(" ORDER BY id LIMIT ")
            .push_bind(i64::from(limit + 1));
        let rows = query
            .build()
            .fetch_all(&self.pool)
            .await
            .map_err(|error| TemplateError::Storage(error.to_string()))?;
        let page_len = limit as usize;
        let has_more = rows.len() > page_len;
        let templates = rows
            .into_iter()
            .take(page_len)
            .map(|row| {
                TemplateRow::from_row(&row)
                    .map_err(|error| TemplateError::Storage(error.to_string()))?
                    .to_domain()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor = if has_more {
            templates.last().map(|template| template.id)
        } else {
            None
        };
        Ok(TemplatePage {
            templates,
            next_cursor,
        })
    }

    async fn update(&self, template: &SubscriptionTemplate) -> Result<(), TemplateError> {
        let updated_at = format_ts(template.updated_at).map_err(TemplateError::Storage)?;
        let active_version_id = template
            .active_version_id
            .map(|id| id.to_string())
            .unwrap_or_default();

        let result = sqlx::query(
            "UPDATE templates SET \
               name = ?, \
               description = ?, \
               active_version_id = ?, \
               active_version = ?, \
               updated_at = ? \
             WHERE id = ?",
        )
        .bind(&template.name)
        .bind(&template.description)
        .bind(&active_version_id)
        .bind(template.active_version as i64)
        .bind(updated_at)
        .bind(template.id.to_string())
        .execute(&self.pool)
        .await
        .map_err(|e| {
            if crate::error_classify::is_unique_violation(&e) {
                TemplateError::NameExists
            } else {
                TemplateError::Storage(e.to_string())
            }
        })?;
        if result.rows_affected() == 0 {
            return Err(TemplateError::TemplateNotFound);
        }
        Ok(())
    }

    async fn delete(&self, id: TemplateId) -> Result<(), TemplateError> {
        // WHY: ON DELETE CASCADE in migration 0007 removes template_versions
        // and generation_cache rows automatically. No manual cascade needed.
        let result = sqlx::query("DELETE FROM templates WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| {
                if e.as_database_error()
                    .is_some_and(|db| db.is_foreign_key_violation())
                {
                    TemplateError::InUse
                } else {
                    TemplateError::Storage(e.to_string())
                }
            })?;
        if result.rows_affected() == 0 {
            return Err(TemplateError::TemplateNotFound);
        }
        Ok(())
    }
}
