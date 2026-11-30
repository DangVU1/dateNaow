//! PostgreSQL implementation of `PartnerNoteRepository`. All SQL for the
//! `partner_notes` and `partner_birthdays` tables lives here. Every query
//! filters by `author_id` (P23).

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::modules::partner_notes::domain::{
    NoteBody, PartnerBirthday, PartnerNote, PartnerNoteRepoError, PartnerNoteRepository,
};

#[derive(Debug, Clone)]
pub struct PgPartnerNoteRepository {
    pool: PgPool,
}

impl PgPartnerNoteRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Deletes every note and the birthday of `author_id` on a connection the
/// caller controls, typically inside the `couples` module's "refresh notes"
/// transaction (P25, P29).
pub async fn delete_all_for_author_in_tx(
    conn: &mut PgConnection,
    author_id: Uuid,
) -> Result<(), PartnerNoteRepoError> {
    sqlx::query!("DELETE FROM partner_notes WHERE author_id = $1", author_id)
        .execute(&mut *conn)
        .await
        .map_err(database)?;
    sqlx::query!(
        "DELETE FROM partner_birthdays WHERE author_id = $1",
        author_id
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    Ok(())
}

/// Database shape of a note row; mapped to the domain `PartnerNote`.
struct NoteRow {
    id: Uuid,
    author_id: Uuid,
    body: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<NoteRow> for PartnerNote {
    fn from(row: NoteRow) -> Self {
        Self {
            id: row.id,
            author_id: row.author_id,
            body: row.body,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

impl PartnerNoteRepository for PgPartnerNoteRepository {
    async fn list(&self, author_id: Uuid) -> Result<Vec<PartnerNote>, PartnerNoteRepoError> {
        let rows = sqlx::query_as!(
            NoteRow,
            r#"SELECT id, author_id, body, created_at, updated_at
               FROM partner_notes
               WHERE author_id = $1
               ORDER BY created_at, id"#,
            author_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        Ok(rows.into_iter().map(PartnerNote::from).collect())
    }

    async fn count(&self, author_id: Uuid) -> Result<i64, PartnerNoteRepoError> {
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM partner_notes WHERE author_id = $1"#,
            author_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)
    }

    async fn create(
        &self,
        author_id: Uuid,
        body: &NoteBody,
    ) -> Result<PartnerNote, PartnerNoteRepoError> {
        let row = sqlx::query_as!(
            NoteRow,
            r#"INSERT INTO partner_notes (author_id, body)
               VALUES ($1, $2)
               RETURNING id, author_id, body, created_at, updated_at"#,
            author_id,
            body.as_str(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;
        Ok(row.into())
    }

    async fn update(
        &self,
        author_id: Uuid,
        id: Uuid,
        body: &NoteBody,
    ) -> Result<Option<PartnerNote>, PartnerNoteRepoError> {
        let row = sqlx::query_as!(
            NoteRow,
            r#"UPDATE partner_notes SET body = $3, updated_at = now()
               WHERE author_id = $1 AND id = $2
               RETURNING id, author_id, body, created_at, updated_at"#,
            author_id,
            id,
            body.as_str(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?;
        Ok(row.map(PartnerNote::from))
    }

    async fn delete(&self, author_id: Uuid, id: Uuid) -> Result<bool, PartnerNoteRepoError> {
        let result = sqlx::query!(
            "DELETE FROM partner_notes WHERE author_id = $1 AND id = $2",
            author_id,
            id,
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(result.rows_affected() > 0)
    }

    async fn get_birthday(
        &self,
        author_id: Uuid,
    ) -> Result<Option<PartnerBirthday>, PartnerNoteRepoError> {
        let Some(row) = sqlx::query!(
            "SELECT day, month, year FROM partner_birthdays WHERE author_id = $1",
            author_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        else {
            return Ok(None);
        };
        PartnerBirthday::restore(row.day, row.month, row.year)
            .map(Some)
            .ok_or_else(|| {
                PartnerNoteRepoError::Database("stored birthday is not a valid date".into())
            })
    }

    async fn set_birthday(
        &self,
        author_id: Uuid,
        birthday: PartnerBirthday,
    ) -> Result<(), PartnerNoteRepoError> {
        sqlx::query!(
            r#"INSERT INTO partner_birthdays (author_id, day, month, year)
               VALUES ($1, $2, $3, $4)
               ON CONFLICT (author_id) DO UPDATE
               SET day = EXCLUDED.day, month = EXCLUDED.month, year = EXCLUDED.year,
                   updated_at = now()"#,
            author_id,
            birthday.day(),
            birthday.month(),
            birthday.year(),
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(())
    }

    async fn clear_birthday(&self, author_id: Uuid) -> Result<(), PartnerNoteRepoError> {
        sqlx::query!(
            "DELETE FROM partner_birthdays WHERE author_id = $1",
            author_id
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(())
    }
}

fn database(error: sqlx::Error) -> PartnerNoteRepoError {
    PartnerNoteRepoError::Database(Box::new(error))
}
