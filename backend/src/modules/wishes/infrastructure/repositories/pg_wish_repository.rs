//! PostgreSQL implementation of `WishRepository`. All SQL for the `wishes`
//! table lives here. Every query filters by `owner_id` (P23).

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::modules::wishes::domain::{Wish, WishBody, WishRepoError, WishRepository};

#[derive(Debug, Clone)]
pub struct PgWishRepository {
    pool: PgPool,
}

impl PgWishRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Deletes every wish of `owner_id` on a connection the caller controls,
/// typically inside the `couples` module's "refresh notes" transaction (P25,
/// P29).
pub async fn delete_all_for_owner_in_tx(
    conn: &mut PgConnection,
    owner_id: Uuid,
) -> Result<(), WishRepoError> {
    sqlx::query!("DELETE FROM wishes WHERE owner_id = $1", owner_id)
        .execute(&mut *conn)
        .await
        .map_err(database)?;
    Ok(())
}

/// Database shape of a wish row; mapped to the domain `Wish`.
struct WishRow {
    id: Uuid,
    owner_id: Uuid,
    body: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<WishRow> for Wish {
    fn from(row: WishRow) -> Self {
        Self {
            id: row.id,
            owner_id: row.owner_id,
            body: row.body,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

impl WishRepository for PgWishRepository {
    async fn list(&self, owner_id: Uuid) -> Result<Vec<Wish>, WishRepoError> {
        let rows = sqlx::query_as!(
            WishRow,
            r#"SELECT id, owner_id, body, created_at, updated_at
               FROM wishes
               WHERE owner_id = $1
               ORDER BY created_at, id"#,
            owner_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        Ok(rows.into_iter().map(Wish::from).collect())
    }

    async fn count(&self, owner_id: Uuid) -> Result<i64, WishRepoError> {
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM wishes WHERE owner_id = $1"#,
            owner_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)
    }

    async fn create(&self, owner_id: Uuid, body: &WishBody) -> Result<Wish, WishRepoError> {
        let row = sqlx::query_as!(
            WishRow,
            r#"INSERT INTO wishes (owner_id, body)
               VALUES ($1, $2)
               RETURNING id, owner_id, body, created_at, updated_at"#,
            owner_id,
            body.as_str(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;
        Ok(row.into())
    }

    async fn update(
        &self,
        owner_id: Uuid,
        id: Uuid,
        body: &WishBody,
    ) -> Result<Option<Wish>, WishRepoError> {
        let row = sqlx::query_as!(
            WishRow,
            r#"UPDATE wishes SET body = $3, updated_at = now()
               WHERE owner_id = $1 AND id = $2
               RETURNING id, owner_id, body, created_at, updated_at"#,
            owner_id,
            id,
            body.as_str(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?;
        Ok(row.map(Wish::from))
    }

    async fn delete(&self, owner_id: Uuid, id: Uuid) -> Result<bool, WishRepoError> {
        let result = sqlx::query!(
            "DELETE FROM wishes WHERE owner_id = $1 AND id = $2",
            owner_id,
            id,
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(result.rows_affected() > 0)
    }
}

fn database(error: sqlx::Error) -> WishRepoError {
    WishRepoError::Database(Box::new(error))
}
