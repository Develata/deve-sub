use deve_sub_domain::source::SourcePage;
use deve_sub_domain::{Source, SourceError};
use deve_sub_kernel::SourceId;
use sqlx::FromRow;
use sqlx::sqlite::SqliteRow;

use super::{SOURCE_COLUMNS, SourceRow, SqliteSourceRepository};

const MAX_SOURCE_PAGE_SIZE: u32 = 100;

impl SqliteSourceRepository {
    pub(super) async fn read_list(
        &self,
        cursor: Option<SourceId>,
        limit: u32,
    ) -> Result<Vec<Source>, SourceError> {
        let rows = self
            .list_rows(cursor, limit.min(MAX_SOURCE_PAGE_SIZE))
            .await?;
        rows.iter().map(|row| self.decode_source(row)).collect()
    }

    pub(super) async fn read_page(
        &self,
        cursor: Option<SourceId>,
        limit: u32,
    ) -> Result<SourcePage, SourceError> {
        let limit = limit.clamp(1, MAX_SOURCE_PAGE_SIZE);
        // The extra row establishes continuation in this read. Decoding it
        // could make an unreadable source on the next page fail this page.
        let rows = self.list_rows(cursor, limit + 1).await?;
        let page_len = limit as usize;
        let sources = rows
            .iter()
            .take(page_len)
            .map(|row| self.decode_source(row))
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor = if rows.len() > page_len {
            sources.last().map(|source| source.id)
        } else {
            None
        };
        Ok(SourcePage {
            sources,
            next_cursor,
        })
    }

    fn decode_source(&self, row: &SqliteRow) -> Result<Source, SourceError> {
        SourceRow::from_row(row)
            .map_err(|error| SourceError::Storage(error.to_string()))?
            .to_domain(self)
    }

    async fn list_rows(
        &self,
        cursor: Option<SourceId>,
        limit: u32,
    ) -> Result<Vec<SqliteRow>, SourceError> {
        let sql = if cursor.is_some() {
            format!("SELECT {SOURCE_COLUMNS} FROM sources WHERE id > ? ORDER BY id LIMIT ?")
        } else {
            format!("SELECT {SOURCE_COLUMNS} FROM sources ORDER BY id LIMIT ?")
        };
        let query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()));
        let query = match cursor {
            Some(cursor) => query.bind(cursor.to_string()),
            None => query,
        };
        query
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(|error| SourceError::Storage(error.to_string()))
    }
}
