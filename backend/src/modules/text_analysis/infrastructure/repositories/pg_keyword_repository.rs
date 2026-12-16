//! PostgreSQL implementation of `KeywordRepository`. All SQL for the
//! `keywords` table lives here.

use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::text_analysis::domain::services::normalize::strip_accents;
use crate::modules::text_analysis::domain::{
    FieldErrors, Keyword, KeywordFilter, KeywordKind, KeywordRepoError, KeywordRepository,
    NewKeyword, Phrase,
};
use crate::shared::pagination::Page;

/// Name of the unique index on `keywords (kind, phrase)` (migration 20261126000002).
const UQ_KEYWORDS_KIND_PHRASE: &str = "uq_keywords_kind_phrase";

#[derive(Debug, Clone)]
pub struct PgKeywordRepository {
    pool: PgPool,
}

impl PgKeywordRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Database shape of a keyword row; mapped to the domain `Keyword` explicitly.
struct KeywordRow {
    id: Uuid,
    kind: String,
    phrase: String,
    gift_name: Option<String>,
    tags: Vec<String>,
    replacement: Option<String>,
}

impl TryFrom<KeywordRow> for Keyword {
    type Error = KeywordRepoError;

    /// Runs the domain rules again, so a row changed outside the API cannot
    /// reach the analyser in a shape it does not expect.
    fn try_from(row: KeywordRow) -> Result<Self, Self::Error> {
        row.into_keyword().map_err(corrupt)
    }
}

impl KeywordRow {
    fn into_keyword(self) -> Result<Keyword, InvalidStoredKeyword> {
        let kind = self.kind.parse::<KeywordKind>().map_err(|_| {
            InvalidStoredKeyword(FieldErrors::from([(
                "kind".to_owned(),
                vec!["invalid".to_owned()],
            )]))
        })?;
        Keyword::validate(
            self.id,
            kind,
            &self.phrase,
            self.gift_name.as_deref(),
            &self.tags,
            self.replacement.as_deref(),
        )
        .map_err(InvalidStoredKeyword)
    }
}

/// A stored keyword that the domain rules reject. Only the failing fields and
/// codes are kept, not the values.
#[derive(Debug, thiserror::Error)]
#[error("stored keyword breaks the dictionary rules: {0:?}")]
struct InvalidStoredKeyword(FieldErrors);

impl KeywordRepository for PgKeywordRepository {
    async fn load_all(&self) -> Result<Vec<Keyword>, KeywordRepoError> {
        let rows = sqlx::query_as!(
            KeywordRow,
            r#"SELECT id, kind, phrase, gift_name, tags, replacement
               FROM keywords
               ORDER BY created_at, id"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;

        // One bad row must not take the whole analyser down: it is skipped
        // and logged by id and error codes, so admins can fix it.
        let keywords = rows
            .into_iter()
            .filter_map(|row| {
                let id = row.id;
                match row.into_keyword() {
                    Ok(keyword) => Some(keyword),
                    Err(InvalidStoredKeyword(errors)) => {
                        tracing::warn!(
                            keyword_id = %id,
                            errors = ?errors,
                            "skipping a stored keyword that breaks the dictionary rules"
                        );
                        None
                    }
                }
            })
            .collect();
        Ok(keywords)
    }

    async fn list(
        &self,
        filter: &KeywordFilter,
        page: Page,
    ) -> Result<(Vec<Keyword>, i64), KeywordRepoError> {
        let kind = filter.kind.map(KeywordKind::as_str);
        let prefix = filter.prefix.as_deref();
        // `starts_with` compares literally, so `%` and `_` need no escaping.
        let total = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM keywords
               WHERE ($1::text IS NULL OR kind = $1)
                 AND ($2::text IS NULL OR starts_with(phrase, $2))"#,
            kind,
            prefix,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;

        let items = sqlx::query_as!(
            KeywordRow,
            r#"SELECT id, kind, phrase, gift_name, tags, replacement
               FROM keywords
               WHERE ($1::text IS NULL OR kind = $1)
                 AND ($2::text IS NULL OR starts_with(phrase, $2))
               ORDER BY phrase, kind, id
               LIMIT $3 OFFSET $4"#,
            kind,
            prefix,
            page.limit(),
            page.offset(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?
        .into_iter()
        .map(Keyword::try_from)
        .collect::<Result<Vec<_>, _>>()?;

        Ok((items, total))
    }

    async fn create(&self, keyword: NewKeyword) -> Result<Keyword, KeywordRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let row = sqlx::query_as!(
            KeywordRow,
            r#"INSERT INTO keywords (kind, phrase, gift_name, tags, replacement)
               VALUES ($1, $2, $3, $4, $5)
               RETURNING id, kind, phrase, gift_name, tags, replacement"#,
            keyword.kind.as_str(),
            keyword.phrase.as_str(),
            keyword.gift_name.as_deref(),
            &keyword.tags,
            keyword.replacement.as_ref().map(Phrase::as_str),
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(unique_or_database)?;
        forget_unrecognized(&mut tx, keyword.phrase.as_str()).await?;
        tx.commit().await.map_err(database)?;

        row.try_into()
    }

    async fn update(&self, id: Uuid, keyword: NewKeyword) -> Result<Keyword, KeywordRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let row = sqlx::query_as!(
            KeywordRow,
            r#"UPDATE keywords
               SET kind = $2, phrase = $3, gift_name = $4, tags = $5, replacement = $6,
                   updated_at = now()
               WHERE id = $1
               RETURNING id, kind, phrase, gift_name, tags, replacement"#,
            id,
            keyword.kind.as_str(),
            keyword.phrase.as_str(),
            keyword.gift_name.as_deref(),
            &keyword.tags,
            keyword.replacement.as_ref().map(Phrase::as_str),
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(unique_or_database)?
        .ok_or(KeywordRepoError::NotFound)?;
        forget_unrecognized(&mut tx, keyword.phrase.as_str()).await?;
        tx.commit().await.map_err(database)?;

        row.try_into()
    }

    async fn delete(&self, id: Uuid) -> Result<bool, KeywordRepoError> {
        let result = sqlx::query!("DELETE FROM keywords WHERE id = $1", id)
            .execute(&self.pool)
            .await
            .map_err(database)?;
        Ok(result.rows_affected() > 0)
    }

    async fn gift_names(&self) -> Result<Vec<String>, KeywordRepoError> {
        sqlx::query_scalar!(
            r#"SELECT DISTINCT gift_name AS "gift_name!"
               FROM keywords
               WHERE kind = 'gift' AND gift_name IS NOT NULL
               ORDER BY gift_name"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)
    }
}

/// A phrase that is now in the dictionary leaves the unrecognised list (P15),
/// together with its unaccented form: the dictionary matches an accented
/// keyword from unaccented input too (`Dictionary::find`). An unaccented
/// keyword does not match accented input, so only the phrase itself goes.
/// Mixed runs are not covered: teencode output keeps its marks (`dc` →
/// `được`), so "dc nen" is recorded as `được nen`, which matches neither
/// form and stays listed until an admin dismisses it.
///
/// Known gap, harmless: a `record` that loaded the old dictionary before this
/// commit, but writes after it and before the caller's `invalidate()`, can
/// put the phrase back. The analyser recognises it from then on, so no one
/// adds users to it: it stays below the 3-user threshold (hidden) and the
/// 90-day prune removes it.
async fn forget_unrecognized(
    tx: &mut sqlx::PgTransaction<'_>,
    phrase: &str,
) -> Result<(), KeywordRepoError> {
    let unaccented = strip_accents(phrase);
    let mut phrases = vec![phrase.to_owned()];
    if unaccented != phrase {
        phrases.push(unaccented);
    }
    sqlx::query!(
        "DELETE FROM unrecognized_keywords WHERE phrase = ANY($1)",
        &phrases
    )
    .execute(&mut **tx)
    .await
    .map_err(database)?;
    Ok(())
}

fn unique_or_database(error: sqlx::Error) -> KeywordRepoError {
    let is_duplicate = error
        .as_database_error()
        .is_some_and(|db| db.constraint() == Some(UQ_KEYWORDS_KIND_PHRASE));
    if is_duplicate {
        KeywordRepoError::Exists
    } else {
        database(error)
    }
}

fn database(error: sqlx::Error) -> KeywordRepoError {
    KeywordRepoError::Database(Box::new(error))
}

/// A stored value that the domain rejects. Only possible if the table was
/// changed outside the API; reported as a storage error.
fn corrupt(error: impl std::error::Error + Send + Sync + 'static) -> KeywordRepoError {
    KeywordRepoError::Database(Box::new(error))
}
