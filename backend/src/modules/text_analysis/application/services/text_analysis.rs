//! `TextAnalysis`: what other modules (`wishes`, `partner_notes`) call to
//! analyse a text and to record its unrecognised phrases (P17, P29).
//!
//! A concrete struct, not a trait (CLAUDE.md §16). It is generic only over the
//! two repositories, so use-case tests can run it on fakes; the composition
//! root names the PostgreSQL version `state::TextAnalysisService`.

use std::sync::Arc;

use uuid::Uuid;

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::record_unrecognized::{
    RecordUnrecognizedCommand, RecordUnrecognizedHandler,
};
use crate::modules::text_analysis::application::services::DictionaryStore;
use crate::modules::text_analysis::domain::{
    KeywordRepository, NoteAnalysis, UnrecognizedRepository, WishAnalysis, analyze_note,
    analyze_wish,
};
use crate::shared::error::display_chain;

pub struct TextAnalysis<K, U> {
    dictionary: Arc<DictionaryStore<K>>,
    recorder: Arc<RecordUnrecognizedHandler<K, U>>,
}

/// Written by hand: a derive would require `K: Clone` and `U: Clone`.
impl<K, U> Clone for TextAnalysis<K, U> {
    fn clone(&self) -> Self {
        Self {
            dictionary: self.dictionary.clone(),
            recorder: self.recorder.clone(),
        }
    }
}

impl<K: KeywordRepository, U: UnrecognizedRepository> TextAnalysis<K, U> {
    /// `recorder` must use the same `dictionary`.
    pub fn new(
        dictionary: Arc<DictionaryStore<K>>,
        recorder: Arc<RecordUnrecognizedHandler<K, U>>,
    ) -> Self {
        Self {
            dictionary,
            recorder,
        }
    }

    /// The shared in-memory dictionary; admin edits call `invalidate` on it.
    pub fn dictionary(&self) -> &Arc<DictionaryStore<K>> {
        &self.dictionary
    }

    pub async fn analyze_wish(&self, text: &str) -> Result<WishAnalysis, TextAnalysisError> {
        let dictionary = self.dictionary.snapshot().await?;
        Ok(analyze_wish(&dictionary, text))
    }

    pub async fn analyze_note(&self, text: &str) -> Result<NoteAnalysis, TextAnalysisError> {
        let dictionary = self.dictionary.snapshot().await?;
        Ok(analyze_note(&dictionary, text))
    }

    /// Call after a wish or a note was saved. Never fails: the text is
    /// already stored, and the unrecognised list is only a help for admins.
    /// A failure is logged by its error chain only, never with the text.
    pub async fn record_unrecognized(&self, user_id: Uuid, text: &str) {
        let command = RecordUnrecognizedCommand {
            user_id,
            text: text.to_owned(),
        };
        if let Err(error) = self.recorder.execute(command).await {
            tracing::warn!(
                error = %display_chain(&error),
                "could not record unrecognised phrases"
            );
        }
    }

    /// Loads the dictionary at startup (see `DictionaryStore::warm_up`).
    pub async fn warm_up(&self) {
        self.dictionary.warm_up().await;
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Mutex;

    use tracing_subscriber::fmt::MakeWriter;

    use super::*;
    use crate::modules::text_analysis::application::record_unrecognized::UserKeySecret;
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };

    type Service = TextAnalysis<Arc<FakeKeywords>, Arc<FakeUnrecognized>>;

    fn service(phrases: Arc<FakeUnrecognized>) -> Service {
        let dictionary = Arc::new(DictionaryStore::new(FakeKeywords::small()));
        let recorder = Arc::new(RecordUnrecognizedHandler::new(
            dictionary.clone(),
            phrases,
            UserKeySecret::new(b"test-keyword-user-secret-at-least-32-bytes"),
        ));
        TextAnalysis::new(dictionary, recorder)
    }

    /// Collects formatted log lines in memory.
    #[derive(Clone, Default)]
    struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

    impl CapturedLogs {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().expect("logs mutex")).into_owned()
        }
    }

    impl io::Write for CapturedLogs {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("logs mutex").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for CapturedLogs {
        type Writer = Self;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    #[tokio::test]
    async fn analyses_with_the_loaded_dictionary() {
        let service = service(FakeUnrecognized::new());
        let wish = service.analyze_wish("muốn son 300k").await.expect("wish");
        assert_eq!(wish.items.len(), 1);
        assert_eq!(wish.price_vnd, Some(300_000));
        let note = service.analyze_note("không son").await.expect("note");
        assert!(note.liked_tags.is_empty());
    }

    #[tokio::test]
    async fn record_failure_is_swallowed_and_logged_without_text() {
        let phrases = FakeUnrecognized::new();
        phrases.fail();
        let service = service(phrases.clone());
        let logs = CapturedLogs::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(logs.clone())
            .with_ansi(false)
            .finish();
        let user_id = Uuid::from_u128(0xC0FFEE);

        {
            // Current-thread runtime: the guard covers the whole call.
            let _guard = tracing::subscriber::set_default(subscriber);
            service
                .record_unrecognized(user_id, "CANARY mình muốn nến sáp ong")
                .await;
        }

        assert_eq!(phrases.calls().len(), 1, "storage was tried");
        let logged = logs.text();
        assert!(
            logged.contains("could not record unrecognised phrases"),
            "{logged}"
        );
        assert!(logged.contains("connection refused"), "{logged}");
        let lower = logged.to_lowercase();
        for secret in ["canary", "nến", "sáp ong"] {
            assert!(!lower.contains(secret), "log leaks {secret:?}: {logged}");
        }
        assert!(!logged.contains(&user_id.to_string()), "{logged}");
    }
}
