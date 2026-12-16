use uuid::Uuid;

use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::get_partner_facts::PartnerFacts;
use crate::modules::partner_notes::domain::PartnerNoteRepository;

pub struct GetPartnerFactsHandler<R> {
    notes: R,
}

impl<R: PartnerNoteRepository> GetPartnerFactsHandler<R> {
    pub fn new(notes: R) -> Self {
        Self { notes }
    }

    /// The birthday and note count the author wrote down about their
    /// partner. `author_id` must come from the authenticated actor: only
    /// the author's own notes are ever read, never the partner's
    /// (CLAUDE.md §0.3).
    pub async fn execute(&self, author_id: Uuid) -> Result<PartnerFacts, PartnerNotesError> {
        let birthday = self.notes.get_birthday(author_id).await?.map(|birthday| {
            (
                u32::from(birthday.day().unsigned_abs()),
                u32::from(birthday.month().unsigned_abs()),
            )
        });
        let has_notes = self.notes.count(author_id).await? > 0;
        Ok(PartnerFacts {
            birthday,
            has_notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        FakeNotes, OWNER, PARTNER, STRANGER,
    };
    use crate::modules::partner_notes::domain::PartnerBirthday;

    fn birthday(day: i16, month: i16, year: Option<i16>) -> PartnerBirthday {
        PartnerBirthday::restore(day, month, year).expect("valid birthday")
    }

    #[tokio::test]
    async fn facts_come_from_the_authors_own_notes_only() {
        let repo = FakeNotes::new();
        repo.seed(PARTNER, "thích đồ ngọt");
        repo.set_birthday(PARTNER, birthday(8, 3, Some(1999)))
            .await
            .expect("set");
        let handler = GetPartnerFactsHandler::new(repo.clone());

        // The owner wrote nothing; the partner's notes about the owner do
        // not count.
        let empty = handler.execute(OWNER).await.expect("facts");
        assert_eq!(
            empty,
            PartnerFacts {
                birthday: None,
                has_notes: false,
            }
        );

        repo.seed(OWNER, "thích nến thơm");
        repo.set_birthday(OWNER, birthday(29, 2, None))
            .await
            .expect("set");
        let facts = handler.execute(OWNER).await.expect("facts");
        assert_eq!(
            facts,
            PartnerFacts {
                birthday: Some((29, 2)),
                has_notes: true,
            }
        );

        assert_eq!(
            handler.execute(STRANGER).await.expect("facts"),
            PartnerFacts {
                birthday: None,
                has_notes: false,
            }
        );

        let reads: Vec<_> = repo
            .calls()
            .into_iter()
            .filter(|(call, _)| *call == "get_birthday" || *call == "count")
            .map(|(_, author)| author)
            .collect();
        assert_eq!(reads, [OWNER, OWNER, OWNER, OWNER, STRANGER, STRANGER]);
    }

    #[test]
    fn debug_never_prints_the_birthday() {
        let facts = PartnerFacts {
            birthday: Some((29, 11)),
            has_notes: true,
        };
        let debug = format!("{facts:?}");
        assert!(!debug.contains("29"), "{debug}");
        assert!(!debug.contains("11"), "{debug}");
    }
}
