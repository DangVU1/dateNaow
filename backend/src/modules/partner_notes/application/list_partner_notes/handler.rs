use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::list_partner_notes::{
    ListPartnerNotesQuery, PartnerNotesOverview,
};
use crate::modules::partner_notes::domain::PartnerNoteRepository;

pub struct ListPartnerNotesHandler<R> {
    notes: R,
}

impl<R: PartnerNoteRepository> ListPartnerNotesHandler<R> {
    pub fn new(notes: R) -> Self {
        Self { notes }
    }

    pub async fn execute(
        &self,
        query: ListPartnerNotesQuery,
    ) -> Result<PartnerNotesOverview, PartnerNotesError> {
        let author_id = query.actor.user_id;
        Ok(PartnerNotesOverview {
            birthday: self.notes.get_birthday(author_id).await?,
            notes: self.notes.list(author_id).await?,
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        ADMIN, FakeNotes, OWNER, PARTNER, admin, user,
    };
    use crate::modules::partner_notes::domain::PartnerBirthday;

    #[tokio::test]
    async fn list_passes_actor_id_as_author() {
        let repo = FakeNotes::new();
        repo.seed(OWNER, "Thích mèo");
        repo.seed(PARTNER, "Thích chó");
        let today = NaiveDate::from_ymd_opt(2026, 11, 25).expect("date");
        let birthday = PartnerBirthday::new(1, 6, None, today).expect("valid");
        repo.set_birthday(OWNER, birthday).await.expect("set");
        let handler = ListPartnerNotesHandler::new(repo.clone());

        let own = handler
            .execute(ListPartnerNotesQuery { actor: user(OWNER) })
            .await
            .expect("list");
        assert_eq!(own.birthday, Some(birthday));
        assert_eq!(
            own.notes
                .iter()
                .map(|n| n.body.as_str())
                .collect::<Vec<_>>(),
            ["Thích mèo"]
        );

        let admin_view = handler
            .execute(ListPartnerNotesQuery { actor: admin() })
            .await
            .expect("list");
        assert_eq!(admin_view.birthday, None);
        assert!(admin_view.notes.is_empty());

        let reads: Vec<_> = repo
            .calls()
            .into_iter()
            .filter(|(call, _)| *call != "set_birthday")
            .collect();
        assert_eq!(
            reads,
            [
                ("get_birthday", OWNER),
                ("list", OWNER),
                ("get_birthday", ADMIN),
                ("list", ADMIN),
            ]
        );
    }
}
