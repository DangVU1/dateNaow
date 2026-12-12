//! Use case (any signed-in user): search the visible places by name,
//! address or district, without accents, and filter by district (P39). Used
//! by the "Thêm chỗ" sheet of the date-plan chat.

mod handler;
mod query;

pub use handler::SearchPlacesHandler;
pub use query::SearchPlacesQuery;
