//! Place photos on disk (P39): `UPLOAD_DIR/places/{uuid}.{jpg|png|webp}`,
//! served by `/media/places`. Names come from the operating system's random
//! number generator, never from the upload, so they cannot be guessed or
//! collide, and logging them reveals nothing the client chose.

use std::io;
use std::path::PathBuf;

use rand::TryRng;
use rand::rngs::SysRng;
use uuid::{Builder, Uuid};

use crate::modules::places::application::photo_format::PhotoFormat;
use crate::modules::places::application::ports::PhotoFiles;

/// Subdirectory of `UPLOAD_DIR` holding place photos, served at
/// `/media/places`.
pub const PLACE_PHOTOS_SUBDIR: &str = "places";

#[derive(Debug, Clone)]
pub struct PhotoStore {
    dir: PathBuf,
}

impl PhotoStore {
    /// A store writing into `dir` (`UPLOAD_DIR/places`), which is created on
    /// the first save if missing.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

/// A random (version 4) UUID from the OS generator.
fn random_uuid() -> io::Result<Uuid> {
    let mut bytes = [0_u8; 16];
    SysRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| io::Error::other("operating system random number generator failed"))?;
    Ok(Builder::from_random_bytes(bytes).into_uuid())
}

/// Whether `name` has the exact shape `save` generates: a lower-case
/// hyphenated UUID and a photo extension. Anything else (a path, `..`, an
/// absolute name) is refused before it is joined onto the directory.
fn is_generated_name(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(extension, "jpg" | "png" | "webp")
        && Uuid::parse_str(stem).is_ok_and(|id| id.hyphenated().to_string() == stem)
}

impl PhotoFiles for PhotoStore {
    async fn save(&self, bytes: &[u8], format: PhotoFormat) -> io::Result<String> {
        tokio::fs::create_dir_all(&self.dir).await?;
        let id = random_uuid()?;
        let name = format!("{id}.{}", format.extension());
        // Written under a temporary name, then renamed: a crash or a failed
        // write never leaves a partial file under a name `/media` serves.
        let temp = self.dir.join(format!("{id}.tmp"));
        if let Err(error) = tokio::fs::write(&temp, bytes).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(error);
        }
        if let Err(error) = tokio::fs::rename(&temp, self.dir.join(&name)).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(error);
        }
        Ok(name)
    }

    async fn delete(&self, name: &str) {
        if !is_generated_name(name) {
            tracing::warn!("refused to delete a place photo with an unexpected name");
            return;
        }
        match tokio::fs::remove_file(self.dir.join(name)).await {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            // The name is server-generated, but it is still left out: the
            // error kind is enough to diagnose, and the orphan is harmless.
            Err(error) => tracing::warn!(?error, "failed to delete a place photo file"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system temp dir, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = random_uuid().expect("random uuid");
            Self(std::env::temp_dir().join(format!("datenaow-test-{id}")))
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn files_in(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("read dir")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("utf-8")
            })
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn save_creates_the_directory_and_writes_a_random_name() {
        let temp = TempDir::new();
        let store = PhotoStore::new(temp.0.join("places"));

        let a = store.save(b"first", PhotoFormat::Png).await.expect("save");
        let b = store
            .save(b"second", PhotoFormat::Webp)
            .await
            .expect("save");

        let stem = a.strip_suffix(".png").expect("png extension");
        assert_eq!(Uuid::parse_str(stem).expect("uuid").get_version_num(), 4);
        assert!(b.ends_with(".webp"), "{b}");
        assert_ne!(a, b);
        // No temporary file is left behind.
        let mut expected = vec![a.clone(), b.clone()];
        expected.sort();
        assert_eq!(files_in(&temp.0.join("places")), expected);
        assert_eq!(
            std::fs::read(temp.0.join("places").join(&a)).expect("read"),
            b"first"
        );
    }

    #[tokio::test]
    async fn delete_removes_the_file_and_ignores_a_missing_one() {
        let temp = TempDir::new();
        let store = PhotoStore::new(temp.0.join("places"));
        let name = store.save(b"x", PhotoFormat::Jpeg).await.expect("save");

        store.delete(&name).await;
        assert!(files_in(&temp.0.join("places")).is_empty());
        // Already gone: no panic, no error.
        store.delete(&name).await;
    }

    /// Review hardening: the name comes from the database, so a value that
    /// is not one this store generates is never joined onto the directory.
    #[tokio::test]
    async fn delete_ignores_names_it_did_not_generate() {
        let temp = TempDir::new();
        let places = temp.0.join("places");
        std::fs::create_dir_all(&places).expect("mkdir");
        let canary = temp.0.join("canary.png");
        std::fs::write(&canary, b"x").expect("write canary");
        let store = PhotoStore::new(places.clone());
        let absolute = canary.to_string_lossy().into_owned();

        for name in [
            "../canary.png",
            absolute.as_str(),
            "canary.png",
            "0193a0b2-0000-4000-8000-000000000000.tmp",
            "0193A0B2-0000-4000-8000-000000000000.png",
            "",
        ] {
            store.delete(name).await;
        }
        assert!(canary.exists(), "a name outside the store was deleted");
    }
}
