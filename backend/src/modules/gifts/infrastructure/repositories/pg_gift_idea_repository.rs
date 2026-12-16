//! PostgreSQL implementation of `GiftIdeaRepository`. All SQL for the
//! `gift_ideas` table lives here.

use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::gifts::domain::{
    FieldErrors, GiftIdea, GiftIdeaFields, GiftIdeaInput, GiftIdeaRepoError, GiftIdeaRepository,
};
use crate::shared::pagination::Page;
use crate::shared::sql::contains_pattern;

#[derive(Debug, Clone)]
pub struct PgGiftIdeaRepository {
    pool: PgPool,
}

impl PgGiftIdeaRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Database shape of a gift idea row; mapped to the domain `GiftIdea`
/// explicitly.
struct GiftIdeaRow {
    id: Uuid,
    name: String,
    gift_type: Option<String>,
    price_min_vnd: i64,
    price_max_vnd: i64,
    tags: Vec<String>,
    occasions: Vec<String>,
    hidden: bool,
}

/// A stored gift idea that the domain rules reject. Only the failing fields
/// and codes are kept, never the values.
#[derive(Debug, thiserror::Error)]
#[error("stored gift idea breaks the gift idea rules: {0:?}")]
struct InvalidStoredGiftIdea(FieldErrors);

impl GiftIdeaRow {
    /// Runs the domain rules again (occasion codes included), so a row
    /// changed outside the API cannot reach gift selection in a shape it
    /// does not expect.
    fn into_idea(self) -> Result<GiftIdea, GiftIdeaRepoError> {
        let fields = GiftIdeaFields::validate(&GiftIdeaInput {
            name: self.name,
            gift_type: self.gift_type,
            price_min_vnd: self.price_min_vnd,
            price_max_vnd: self.price_max_vnd,
            tags: self.tags,
            occasions: self.occasions,
        })
        .map_err(|errors| GiftIdeaRepoError::Database(Box::new(InvalidStoredGiftIdea(errors))))?;
        Ok(GiftIdea {
            id: self.id,
            fields,
            hidden: self.hidden,
        })
    }
}

fn into_ideas(rows: Vec<GiftIdeaRow>) -> Result<Vec<GiftIdea>, GiftIdeaRepoError> {
    rows.into_iter().map(GiftIdeaRow::into_idea).collect()
}

/// The occasion codes of `fields`, as stored.
fn occasion_codes(fields: &GiftIdeaFields) -> Vec<String> {
    fields
        .occasions
        .iter()
        .map(|occasion| occasion.as_str().to_owned())
        .collect()
}

impl GiftIdeaRepository for PgGiftIdeaRepository {
    async fn list_admin(
        &self,
        search: Option<&str>,
        hidden: Option<bool>,
        page: Page,
    ) -> Result<(Vec<GiftIdea>, i64), GiftIdeaRepoError> {
        let pattern = search.map(contains_pattern);
        let total = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM gift_ideas
               WHERE ($1::text IS NULL OR search_text LIKE $1 ESCAPE '\')
                 AND ($2::bool IS NULL OR (hidden_at IS NOT NULL) = $2)"#,
            pattern.as_deref(),
            hidden,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;

        let rows = sqlx::query_as!(
            GiftIdeaRow,
            r#"SELECT id, name, gift_type, price_min_vnd, price_max_vnd, tags, occasions,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM gift_ideas
               WHERE ($1::text IS NULL OR search_text LIKE $1 ESCAPE '\')
                 AND ($2::bool IS NULL OR (hidden_at IS NOT NULL) = $2)
               ORDER BY name, id
               LIMIT $3 OFFSET $4"#,
            pattern.as_deref(),
            hidden,
            page.limit(),
            page.offset(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;

        Ok((into_ideas(rows)?, total))
    }

    async fn get(&self, id: Uuid) -> Result<Option<GiftIdea>, GiftIdeaRepoError> {
        sqlx::query_as!(
            GiftIdeaRow,
            r#"SELECT id, name, gift_type, price_min_vnd, price_max_vnd, tags, occasions,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM gift_ideas
               WHERE id = $1"#,
            id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .map(GiftIdeaRow::into_idea)
        .transpose()
    }

    async fn create(&self, fields: &GiftIdeaFields) -> Result<GiftIdea, GiftIdeaRepoError> {
        let id = sqlx::query_scalar!(
            r#"INSERT INTO gift_ideas
                   (name, gift_type, price_min_vnd, price_max_vnd, tags, occasions, search_text)
               VALUES ($1, $2, $3, $4, $5, $6, $7)
               RETURNING id"#,
            fields.name,
            fields.gift_type,
            fields.price_min_vnd,
            fields.price_max_vnd,
            &fields.tags,
            &occasion_codes(fields),
            fields.search_text(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;
        Ok(GiftIdea {
            id,
            fields: fields.clone(),
            hidden: false,
        })
    }

    async fn update(
        &self,
        id: Uuid,
        fields: &GiftIdeaFields,
    ) -> Result<GiftIdea, GiftIdeaRepoError> {
        let hidden = sqlx::query_scalar!(
            r#"UPDATE gift_ideas
               SET name = $2, gift_type = $3, price_min_vnd = $4, price_max_vnd = $5,
                   tags = $6, occasions = $7, search_text = $8, updated_at = now()
               WHERE id = $1
               RETURNING hidden_at IS NOT NULL AS "hidden!""#,
            id,
            fields.name,
            fields.gift_type,
            fields.price_min_vnd,
            fields.price_max_vnd,
            &fields.tags,
            &occasion_codes(fields),
            fields.search_text(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .ok_or(GiftIdeaRepoError::NotFound)?;
        Ok(GiftIdea {
            id,
            fields: fields.clone(),
            hidden,
        })
    }

    async fn set_hidden(&self, id: Uuid, hidden: bool) -> Result<GiftIdea, GiftIdeaRepoError> {
        // Old values on the right-hand side: an idea hidden again keeps its
        // first `hidden_at`, and `updated_at` moves only on a real change.
        sqlx::query_as!(
            GiftIdeaRow,
            r#"UPDATE gift_ideas
               SET hidden_at = CASE WHEN $2 THEN COALESCE(hidden_at, now()) ELSE NULL END,
                   updated_at = CASE WHEN (hidden_at IS NOT NULL) = $2
                                     THEN updated_at ELSE now() END
               WHERE id = $1
               RETURNING id, name, gift_type, price_min_vnd, price_max_vnd, tags, occasions,
                         hidden_at IS NOT NULL AS "hidden!""#,
            id,
            hidden,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .ok_or(GiftIdeaRepoError::NotFound)?
        .into_idea()
    }

    async fn visible(&self) -> Result<Vec<GiftIdea>, GiftIdeaRepoError> {
        let rows = sqlx::query_as!(
            GiftIdeaRow,
            r#"SELECT id, name, gift_type, price_min_vnd, price_max_vnd, tags, occasions,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM gift_ideas
               WHERE hidden_at IS NULL
               ORDER BY name, id"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        // One bad row must not take gift selection down: it is skipped and
        // logged by id and error codes only (no name, tag or price), so an
        // admin can fix it. Same rule as `PgPlaceRepository::visible`.
        let ideas = rows
            .into_iter()
            .filter_map(|row| {
                let id = row.id;
                match row.into_idea() {
                    Ok(idea) => Some(idea),
                    Err(error) => {
                        tracing::warn!(
                            gift_idea_id = %id,
                            error = %crate::shared::error::display_chain(&error),
                            "skipping a stored gift idea that breaks the gift idea rules"
                        );
                        None
                    }
                }
            })
            .collect();
        Ok(ideas)
    }
}

fn database(error: sqlx::Error) -> GiftIdeaRepoError {
    GiftIdeaRepoError::Database(Box::new(error))
}
