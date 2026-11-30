//! PostgreSQL implementation of `UnrecognizedRepository`. All SQL for the
//! `unrecognized_keywords` and `unrecognized_keyword_users` tables lives here.

use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::text_analysis::domain::{
    MIN_DISTINCT_USERS, UNRECOGNIZED_RETENTION_DAYS, UnrecognizedEntry, UnrecognizedRecord,
    UnrecognizedRepoError, UnrecognizedRepository,
};
use crate::shared::pagination::Page;

#[derive(Debug, Clone)]
pub struct PgUnrecognizedRepository {
    pool: PgPool,
}

impl PgUnrecognizedRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl UnrecognizedRepository for PgUnrecognizedRepository {
    async fn prune_expired(&self) -> Result<(), UnrecognizedRepoError> {
        // Its own statement, so the old rows are not locked while a record's
        // upsert runs (same idea as the attempt limiter).
        sqlx::query!(
            r#"DELETE FROM unrecognized_keywords k
               WHERE k.created_at < now() - make_interval(days => $1)
                 AND (SELECT count(*) FROM unrecognized_keyword_users u
                      WHERE u.keyword_id = k.id) < $2"#,
            UNRECOGNIZED_RETENTION_DAYS,
            MIN_DISTINCT_USERS,
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(())
    }

    async fn record(&self, records: &[UnrecognizedRecord]) -> Result<(), UnrecognizedRepoError> {
        if records.is_empty() {
            return Ok(());
        }
        let phrases: Vec<String> = records.iter().map(|r| r.phrase.clone()).collect();
        let user_keys: Vec<Vec<u8>> = records.iter().map(|r| r.user_key.to_vec()).collect();
        // One statement: upsert every phrase (DO UPDATE so existing rows are
        // returned and locked), then add each user key once. DISTINCT: a
        // DO UPDATE may not touch the same row twice in one statement.
        sqlx::query!(
            r#"WITH input AS (
                   SELECT phrase, user_key
                   FROM UNNEST($1::text[], $2::bytea[]) AS t (phrase, user_key)
               ),
               upserted AS (
                   INSERT INTO unrecognized_keywords (phrase)
                   SELECT DISTINCT phrase FROM input ORDER BY phrase
                   ON CONFLICT (phrase) DO UPDATE SET phrase = EXCLUDED.phrase
                   RETURNING id, phrase
               )
               INSERT INTO unrecognized_keyword_users (keyword_id, user_key)
               SELECT DISTINCT upserted.id, input.user_key
               FROM upserted JOIN input ON input.phrase = upserted.phrase
               ON CONFLICT DO NOTHING"#,
            &phrases,
            &user_keys,
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(())
    }

    async fn list_visible(
        &self,
        page: Page,
    ) -> Result<(Vec<UnrecognizedEntry>, i64), UnrecognizedRepoError> {
        let total = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM (
                   SELECT u.keyword_id FROM unrecognized_keyword_users u
                   GROUP BY u.keyword_id
                   HAVING count(*) >= $1
               ) AS visible"#,
            MIN_DISTINCT_USERS,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;

        let items = sqlx::query_as!(
            UnrecognizedEntry,
            r#"SELECT k.id, k.phrase, count(*) AS "user_count!"
               FROM unrecognized_keywords k
               JOIN unrecognized_keyword_users u ON u.keyword_id = k.id
               GROUP BY k.id, k.phrase
               HAVING count(*) >= $1
               ORDER BY count(*) DESC, k.phrase
               LIMIT $2 OFFSET $3"#,
            MIN_DISTINCT_USERS,
            page.limit(),
            page.offset(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;

        Ok((items, total))
    }

    async fn delete(&self, id: Uuid) -> Result<bool, UnrecognizedRepoError> {
        let result = sqlx::query!("DELETE FROM unrecognized_keywords WHERE id = $1", id)
            .execute(&self.pool)
            .await
            .map_err(database)?;
        Ok(result.rows_affected() > 0)
    }
}

fn database(error: sqlx::Error) -> UnrecognizedRepoError {
    UnrecognizedRepoError::Database(Box::new(error))
}
