//! PostgreSQL implementation of `PlaceRepository`. All SQL for the `places`
//! and `place_opening_hours` tables lives here. Places are read with one
//! query and their opening hours with a second one for all of them, then
//! merged in memory (no N+1).

use std::collections::HashMap;

use chrono::NaiveTime;
use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::places::domain::{
    Category, DayRange, FieldErrors, Place, PlaceFields, PlaceFilter, PlaceInput, PlaceRepoError,
    PlaceRepository,
};
use crate::shared::pagination::Page;

#[derive(Debug, Clone)]
pub struct PgPlaceRepository {
    pool: PgPool,
}

impl PgPlaceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Database shape of a place row; mapped to the domain `Place` explicitly.
struct PlaceRow {
    id: Uuid,
    name: String,
    address: String,
    district: String,
    lat: f64,
    lng: f64,
    price_min_vnd: i64,
    price_max_vnd: i64,
    rating_x10: i16,
    category: String,
    tags: Vec<String>,
    photo_file: Option<String>,
    hidden: bool,
}

/// Database shape of an opening range.
struct HoursRow {
    place_id: Uuid,
    weekday: i16,
    opens_at: NaiveTime,
    closes_at: NaiveTime,
}

/// A stored place that the domain rules reject. Only the failing fields and
/// codes are kept, never the values.
#[derive(Debug, thiserror::Error)]
#[error("stored place breaks the place rules: {0:?}")]
struct InvalidStoredPlace(FieldErrors);

impl PlaceRow {
    /// Runs the domain rules again, so a row changed outside the API cannot
    /// reach recommendation in a shape it does not expect.
    fn into_place(self, hours: Vec<DayRange>) -> Result<Place, InvalidStoredPlace> {
        let category = self.category.parse::<Category>().map_err(|_| {
            InvalidStoredPlace(FieldErrors::from([(
                "category".to_owned(),
                vec!["invalid".to_owned()],
            )]))
        })?;
        let fields = PlaceFields::validate(&PlaceInput {
            name: self.name,
            address: self.address,
            area: self.district,
            lat: self.lat,
            lng: self.lng,
            price_min_vnd: self.price_min_vnd,
            price_max_vnd: self.price_max_vnd,
            rating_x10: self.rating_x10,
            category,
            tags: self.tags,
            hours,
        })
        .map_err(InvalidStoredPlace)?;
        Ok(Place {
            id: self.id,
            fields,
            photo_file: self.photo_file,
            hidden: self.hidden,
        })
    }
}

impl PgPlaceRepository {
    /// The opening ranges of these places, by place id, in one query.
    async fn hours_of(&self, ids: &[Uuid]) -> Result<HashMap<Uuid, Vec<DayRange>>, PlaceRepoError> {
        hours_of(&self.pool, ids).await
    }

    /// Loads the hours of `rows` and maps every row; a row the domain
    /// rejects is a storage error.
    async fn with_hours(&self, rows: Vec<PlaceRow>) -> Result<Vec<Place>, PlaceRepoError> {
        let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
        let mut hours = self.hours_of(&ids).await?;
        rows.into_iter()
            .map(|row| {
                let ranges = hours.remove(&row.id).unwrap_or_default();
                row.into_place(ranges).map_err(corrupt)
            })
            .collect()
    }
}

impl PlaceRepository for PgPlaceRepository {
    async fn list(
        &self,
        filter: &PlaceFilter,
        page: Page,
    ) -> Result<(Vec<Place>, i64), PlaceRepoError> {
        let pattern = filter.search.as_deref().map(contains_pattern);
        let district = filter.district.as_deref();
        let total = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM places
               WHERE ($1::text IS NULL OR search_text LIKE $1 ESCAPE '\')
                 AND ($2::text IS NULL OR district = $2)
                 AND ($3::bool IS NULL OR (hidden_at IS NOT NULL) = $3)"#,
            pattern.as_deref(),
            district,
            filter.hidden,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;

        let rows = sqlx::query_as!(
            PlaceRow,
            r#"SELECT id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                      rating_x10, category, tags, photo_file,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM places
               WHERE ($1::text IS NULL OR search_text LIKE $1 ESCAPE '\')
                 AND ($2::text IS NULL OR district = $2)
                 AND ($3::bool IS NULL OR (hidden_at IS NOT NULL) = $3)
               ORDER BY name, id
               LIMIT $4 OFFSET $5"#,
            pattern.as_deref(),
            district,
            filter.hidden,
            page.limit(),
            page.offset(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;

        Ok((self.with_hours(rows).await?, total))
    }

    async fn find(&self, id: Uuid) -> Result<Option<Place>, PlaceRepoError> {
        let row = sqlx::query_as!(
            PlaceRow,
            r#"SELECT id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                      rating_x10, category, tags, photo_file,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM places
               WHERE id = $1"#,
            id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?;
        match row {
            Some(row) => Ok(self.with_hours(vec![row]).await?.pop()),
            None => Ok(None),
        }
    }

    async fn visible(&self) -> Result<Vec<Place>, PlaceRepoError> {
        let rows = sqlx::query_as!(
            PlaceRow,
            r#"SELECT id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                      rating_x10, category, tags, photo_file,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM places
               WHERE hidden_at IS NULL
               ORDER BY name, id"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
        let mut hours = self.hours_of(&ids).await?;

        // One bad row must not take recommendation down: it is skipped and
        // logged by id and error codes only (no place text), so an admin
        // can fix it.
        let places = rows
            .into_iter()
            .filter_map(|row| {
                let id = row.id;
                let ranges = hours.remove(&id).unwrap_or_default();
                match row.into_place(ranges) {
                    Ok(place) => Some(place),
                    Err(InvalidStoredPlace(errors)) => {
                        tracing::warn!(
                            place_id = %id,
                            errors = ?errors,
                            "skipping a stored place that breaks the place rules"
                        );
                        None
                    }
                }
            })
            .collect();
        Ok(places)
    }

    async fn find_many(&self, ids: &[Uuid]) -> Result<Vec<Place>, PlaceRepoError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as!(
            PlaceRow,
            r#"SELECT id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                      rating_x10, category, tags, photo_file,
                      hidden_at IS NOT NULL AS "hidden!"
               FROM places
               WHERE id = ANY($1)"#,
            ids,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        self.with_hours(rows).await
    }

    async fn create(&self, fields: &PlaceFields) -> Result<Place, PlaceRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let id = sqlx::query_scalar!(
            r#"INSERT INTO places
                 (name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                  rating_x10, category, tags, search_text)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
               RETURNING id"#,
            fields.name,
            fields.address,
            fields.area,
            fields.location.lat,
            fields.location.lng,
            fields.price_min_vnd,
            fields.price_max_vnd,
            fields.rating_x10,
            fields.category.as_str(),
            &fields.tags,
            fields.search_text(),
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database)?;
        insert_hours(&mut tx, id, fields).await?;
        tx.commit().await.map_err(database)?;

        Ok(Place {
            id,
            fields: fields.clone(),
            photo_file: None,
            hidden: false,
        })
    }

    async fn update(&self, id: Uuid, fields: &PlaceFields) -> Result<Place, PlaceRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        // The row lock taken here serialises concurrent updates of the same
        // place, so their hour replacements cannot interleave.
        let kept = sqlx::query!(
            r#"UPDATE places
               SET name = $2, address = $3, district = $4, lat = $5, lng = $6,
                   price_min_vnd = $7, price_max_vnd = $8, rating_x10 = $9,
                   category = $10, tags = $11, search_text = $12, updated_at = now()
               WHERE id = $1
               RETURNING photo_file, hidden_at IS NOT NULL AS "hidden!""#,
            id,
            fields.name,
            fields.address,
            fields.area,
            fields.location.lat,
            fields.location.lng,
            fields.price_min_vnd,
            fields.price_max_vnd,
            fields.rating_x10,
            fields.category.as_str(),
            &fields.tags,
            fields.search_text(),
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        .ok_or(PlaceRepoError::NotFound)?;
        sqlx::query!("DELETE FROM place_opening_hours WHERE place_id = $1", id)
            .execute(&mut *tx)
            .await
            .map_err(database)?;
        insert_hours(&mut tx, id, fields).await?;
        tx.commit().await.map_err(database)?;

        Ok(Place {
            id,
            fields: fields.clone(),
            photo_file: kept.photo_file,
            hidden: kept.hidden,
        })
    }

    async fn set_hidden(&self, id: Uuid, hidden: bool) -> Result<Place, PlaceRepoError> {
        // Old values on the right-hand side: a place hidden again keeps its
        // first `hidden_at`, and `updated_at` moves only on a real change.
        let row = sqlx::query_as!(
            PlaceRow,
            r#"UPDATE places
               SET hidden_at = CASE WHEN $2 THEN COALESCE(hidden_at, now()) ELSE NULL END,
                   updated_at = CASE WHEN (hidden_at IS NOT NULL) = $2
                                     THEN updated_at ELSE now() END
               WHERE id = $1
               RETURNING id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                         rating_x10, category, tags, photo_file,
                         hidden_at IS NOT NULL AS "hidden!""#,
            id,
            hidden,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .ok_or(PlaceRepoError::NotFound)?;
        self.with_hours(vec![row])
            .await?
            .pop()
            .ok_or(PlaceRepoError::NotFound)
    }

    async fn set_photo(
        &self,
        id: Uuid,
        photo_file: Option<&str>,
    ) -> Result<(Place, Option<String>), PlaceRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        // The old name is read under the row lock: a concurrent upload waits
        // here and then sees this call's file as its old one, so neither
        // deletes a file the database still points at. `NO KEY UPDATE` (the
        // lock the `UPDATE` below takes anyway) is enough: it does not block
        // the `KEY SHARE` locks of foreign keys, such as chat lines naming
        // this place.
        let previous = sqlx::query_scalar!(
            "SELECT photo_file FROM places WHERE id = $1 FOR NO KEY UPDATE",
            id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        .ok_or(PlaceRepoError::NotFound)?;
        let row = sqlx::query_as!(
            PlaceRow,
            r#"UPDATE places
               SET photo_file = $2,
                   updated_at = CASE WHEN photo_file IS NOT DISTINCT FROM $2
                                     THEN updated_at ELSE now() END
               WHERE id = $1
               RETURNING id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
                         rating_x10, category, tags, photo_file,
                         hidden_at IS NOT NULL AS "hidden!""#,
            id,
            photo_file,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database)?;
        // Built before the commit: once committed, the only error left is
        // the commit's own, so an `Err` never hides a saved change.
        let ranges = hours_of(&mut *tx, &[row.id])
            .await?
            .remove(&row.id)
            .unwrap_or_default();
        let place = row.into_place(ranges).map_err(corrupt)?;
        tx.commit()
            .await
            .map_err(|error| PlaceRepoError::Unconfirmed(Box::new(error)))?;
        Ok((place, previous))
    }
}

/// Opening ranges of places `ids`, by place, through `executor` (the pool,
/// or a transaction that must see its own writes).
async fn hours_of<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<DayRange>>, PlaceRepoError> {
    let mut by_place: HashMap<Uuid, Vec<DayRange>> = HashMap::new();
    if ids.is_empty() {
        return Ok(by_place);
    }
    let rows = sqlx::query_as!(
        HoursRow,
        r#"SELECT place_id, weekday, opens_at, closes_at
               FROM place_opening_hours
               WHERE place_id = ANY($1)
               ORDER BY place_id, weekday, opens_at"#,
        ids,
    )
    .fetch_all(executor)
    .await
    .map_err(database)?;
    for row in rows {
        let weekday = u8::try_from(row.weekday).map_err(corrupt)?;
        by_place.entry(row.place_id).or_default().push(DayRange {
            weekday,
            opens_at: row.opens_at,
            closes_at: row.closes_at,
        });
    }
    Ok(by_place)
}

/// Writes the opening ranges of `fields` for place `id`, in one statement.
async fn insert_hours(
    tx: &mut sqlx::PgTransaction<'_>,
    id: Uuid,
    fields: &PlaceFields,
) -> Result<(), PlaceRepoError> {
    let ranges = &fields.hours.ranges;
    if ranges.is_empty() {
        return Ok(());
    }
    let weekdays: Vec<i16> = ranges.iter().map(|r| i16::from(r.weekday)).collect();
    let opens: Vec<NaiveTime> = ranges.iter().map(|r| r.opens_at).collect();
    let closes: Vec<NaiveTime> = ranges.iter().map(|r| r.closes_at).collect();
    sqlx::query!(
        r#"INSERT INTO place_opening_hours (place_id, weekday, opens_at, closes_at)
           SELECT $1, h.weekday, h.opens_at, h.closes_at
           FROM UNNEST($2::int2[], $3::time[], $4::time[]) AS h(weekday, opens_at, closes_at)"#,
        id,
        &weekdays,
        &opens,
        &closes,
    )
    .execute(&mut **tx)
    .await
    .map_err(database)?;
    Ok(())
}

/// `LIKE` pattern matching `key` anywhere, with `\`, `%` and `_` escaped
/// (used with `ESCAPE '\'`), so the key is compared literally.
fn contains_pattern(key: &str) -> String {
    let mut pattern = String::with_capacity(key.len() + 2);
    pattern.push('%');
    for c in key.chars() {
        if matches!(c, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push('%');
    pattern
}

fn database(error: sqlx::Error) -> PlaceRepoError {
    PlaceRepoError::Database(Box::new(error))
}

/// A stored value that the domain rejects. Only possible if the tables were
/// changed outside the API; reported as a storage error.
fn corrupt(error: impl std::error::Error + Send + Sync + 'static) -> PlaceRepoError {
    PlaceRepoError::Database(Box::new(error))
}

#[cfg(test)]
mod tests {
    use super::contains_pattern;

    #[test]
    fn contains_pattern_escapes_like_wildcards() {
        assert_eq!(contains_pattern("pho hoa"), "%pho hoa%");
        assert_eq!(contains_pattern("100%"), "%100\\%%");
        assert_eq!(contains_pattern("a_b"), "%a\\_b%");
        assert_eq!(contains_pattern("c:\\x"), "%c:\\\\x%");
        assert_eq!(contains_pattern(""), "%%");
    }
}
