//! Wishes domain: the wish body, the stored wish and the repository
//! contract. No dependency on Axum, SQLx or HTTP.

use std::collections::BTreeMap;

pub mod entities {
    pub mod wish;
}
pub mod repositories {
    pub mod wish_repository;
}
pub mod value_objects {
    pub mod wish_body;
}

/// Field name to error codes. Same shape as `shared::error::FieldErrors`,
/// defined here so the domain does not depend on the HTTP layer.
pub type FieldErrors = BTreeMap<String, Vec<String>>;

pub use entities::wish::Wish;
pub use repositories::wish_repository::{MAX_WISHES_PER_OWNER, WishRepoError, WishRepository};
pub use value_objects::wish_body::{MAX_WISH_CHARS, WishBody};

/// `{field: [code]}`.
pub(crate) fn field_error(field: &str, code: &str) -> FieldErrors {
    let mut fields = FieldErrors::new();
    fields.insert(field.to_owned(), vec![code.to_owned()]);
    fields
}
