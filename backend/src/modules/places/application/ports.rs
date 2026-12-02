//! What the places use cases need from outside the database: storage for
//! photo files (P39). `infrastructure::PhotoStore` implements it on disk;
//! the trait keeps the use case free of file-system code and lets its unit
//! tests run on an in-memory fake.

use std::future::Future;

use crate::modules::places::application::photo_format::PhotoFormat;

pub trait PhotoFiles: Send + Sync + 'static {
    /// Stores `bytes` under a new random name `{uuid}.{extension}` and
    /// returns that name. Never leaves a partly written file under that name.
    fn save(
        &self,
        bytes: &[u8],
        format: PhotoFormat,
    ) -> impl Future<Output = std::io::Result<String>> + Send;

    /// Removes a stored file. Best effort: a missing file is fine, and other
    /// failures are logged, not returned, because the database no longer
    /// points at the file and the request has already succeeded.
    fn delete(&self, name: &str) -> impl Future<Output = ()> + Send;
}
