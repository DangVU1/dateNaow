use std::fmt;
use std::sync::Arc;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::record_unrecognized::RecordUnrecognizedCommand;
use crate::modules::text_analysis::application::services::DictionaryStore;
use crate::modules::text_analysis::domain::{
    KeywordRepository, UnrecognizedRecord, UnrecognizedRepository, unrecognized_phrases,
};
use crate::shared::error::display_chain;

/// The `KEYWORD_USER_SECRET` key of the per-phrase user hash (P15). Kept out
/// of the database, so a leaked copy of the tables alone cannot tell which
/// user wrote a phrase.
#[derive(Clone)]
pub struct UserKeySecret(Arc<[u8]>);

impl UserKeySecret {
    pub fn new(secret: &[u8]) -> Self {
        Self(Arc::from(secret))
    }
}

impl fmt::Debug for UserKeySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UserKeySecret(\"***\")")
    }
}

/// `SHA-256(secret ‖ 0x00 ‖ phrase ‖ 0x00 ‖ user_id as 16 raw bytes)` (P15,
/// P28). It differs for every phrase, so the rows of one user cannot be
/// joined across phrases.
pub fn user_key(secret: &UserKeySecret, phrase: &str, user_id: Uuid) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(&secret.0);
    hasher.update([0u8]);
    hasher.update(phrase.as_bytes());
    hasher.update([0u8]);
    hasher.update(user_id.as_bytes());
    hasher.finalize().into()
}

pub struct RecordUnrecognizedHandler<K, U> {
    dictionary: Arc<DictionaryStore<K>>,
    phrases: U,
    secret: UserKeySecret,
}

impl<K: KeywordRepository, U: UnrecognizedRepository> RecordUnrecognizedHandler<K, U> {
    pub fn new(dictionary: Arc<DictionaryStore<K>>, phrases: U, secret: UserKeySecret) -> Self {
        Self {
            dictionary,
            phrases,
            secret,
        }
    }

    /// Stores the 1-3 syllable runs of `text` that the current dictionary
    /// does not know, each with the keyed hash of (phrase, user). Never the
    /// text and never the user id.
    pub async fn execute(
        &self,
        command: RecordUnrecognizedCommand,
    ) -> Result<(), TextAnalysisError> {
        let dictionary = self.dictionary.snapshot().await?;
        let records: Vec<UnrecognizedRecord> = unrecognized_phrases(&dictionary, &command.text)
            .into_iter()
            .map(|phrase| UnrecognizedRecord {
                user_key: user_key(&self.secret, &phrase, command.user_id),
                phrase,
            })
            .collect();
        if records.is_empty() {
            return Ok(());
        }
        // Best effort, like the attempt limiter's prune: a failure is logged
        // (error chain only, no user content) and the record goes on.
        if let Err(error) = self.phrases.prune_expired().await {
            tracing::warn!(
                error = %display_chain(&error),
                "failed to prune expired unrecognised phrases"
            );
        }
        self.phrases.record(&records).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };

    const SECRET: &[u8] = b"test-keyword-user-secret-at-least-32-bytes";

    fn handler(
        phrases: Arc<FakeUnrecognized>,
    ) -> RecordUnrecognizedHandler<Arc<FakeKeywords>, Arc<FakeUnrecognized>> {
        let dictionary = Arc::new(DictionaryStore::new(FakeKeywords::small()));
        RecordUnrecognizedHandler::new(dictionary, phrases, UserKeySecret::new(SECRET))
    }

    fn command(user_id: Uuid, text: &str) -> RecordUnrecognizedCommand {
        RecordUnrecognizedCommand {
            user_id,
            text: text.to_owned(),
        }
    }

    #[test]
    fn user_key_matches_the_p15_formula() {
        let user_id = Uuid::from_u128(0x1234);
        let mut input = SECRET.to_vec();
        input.push(0);
        input.extend_from_slice("nến sáp ong".as_bytes());
        input.push(0);
        input.extend_from_slice(user_id.as_bytes());
        let expected: [u8; 32] = Sha256::digest(&input).into();

        let secret = UserKeySecret::new(SECRET);
        assert_eq!(user_key(&secret, "nến sáp ong", user_id), expected);
        assert_ne!(user_key(&secret, "gối ôm", user_id), expected);
        assert_ne!(
            user_key(&secret, "nến sáp ong", Uuid::from_u128(1)),
            expected
        );
        let other = UserKeySecret::new(b"another-secret-that-is-32-bytes-long");
        assert_ne!(user_key(&other, "nến sáp ong", user_id), expected);
    }

    #[test]
    fn secret_debug_is_redacted() {
        let debug = format!("{:?}", UserKeySecret::new(SECRET));
        assert!(!debug.contains("test-keyword"), "{debug}");
    }

    #[tokio::test]
    async fn records_each_unknown_phrase_with_its_own_key() {
        let phrases = FakeUnrecognized::new();
        let user_id = Uuid::from_u128(7);

        handler(phrases.clone())
            .execute(command(user_id, "Mình muốn nến sáp ong, không son 300k"))
            .await
            .expect("record");

        let calls = phrases.calls();
        assert_eq!(calls.len(), 1);
        let secret = UserKeySecret::new(SECRET);
        assert_eq!(
            calls[0],
            [UnrecognizedRecord {
                phrase: "nến sáp ong".to_owned(),
                user_key: user_key(&secret, "nến sáp ong", user_id),
            }]
        );
    }

    #[tokio::test]
    async fn text_without_unknown_phrases_does_not_touch_storage() {
        let phrases = FakeUnrecognized::new();
        handler(phrases.clone())
            .execute(command(Uuid::from_u128(7), "mình muốn son 300k"))
            .await
            .expect("record");
        assert!(phrases.calls().is_empty());
    }

    #[tokio::test]
    async fn prune_runs_before_each_record() {
        let phrases = FakeUnrecognized::new();
        handler(phrases.clone())
            .execute(command(Uuid::from_u128(7), "nến sáp ong"))
            .await
            .expect("record");
        assert_eq!(phrases.prunes(), 1);
        assert_eq!(phrases.calls().len(), 1);
    }

    #[tokio::test]
    async fn prune_failure_does_not_stop_recording() {
        let phrases = FakeUnrecognized::new();
        phrases.fail_prune();
        handler(phrases.clone())
            .execute(command(Uuid::from_u128(7), "nến sáp ong"))
            .await
            .expect("record despite prune failure");
        assert_eq!(phrases.prunes(), 1);
        assert_eq!(phrases.calls().len(), 1);
    }

    #[tokio::test]
    async fn storage_failure_is_returned() {
        let phrases = FakeUnrecognized::new();
        phrases.fail();
        let error = handler(phrases)
            .execute(command(Uuid::from_u128(7), "nến sáp ong"))
            .await
            .expect_err("storage fails");
        assert!(matches!(error, TextAnalysisError::Internal(_)));
    }
}
