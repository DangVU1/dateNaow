use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::clear_partner_birthday::ClearPartnerBirthdayCommand;
use crate::modules::partner_notes::domain::PartnerNoteRepository;

pub struct ClearPartnerBirthdayHandler<R> {
    notes: R,
}

impl<R: PartnerNoteRepository> ClearPartnerBirthdayHandler<R> {
    pub fn new(notes: R) -> Self {
        Self { notes }
    }

    pub async fn execute(
        &self,
        command: ClearPartnerBirthdayCommand,
    ) -> Result<(), PartnerNotesError> {
        Ok(self.notes.clear_birthday(command.actor.user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        FakeNotes, OWNER, PARTNER, user,
    };
    use crate::modules::partner_notes::domain::PartnerBirthday;

    #[tokio::test]
    async fn clears_only_the_actors_birthday() {
        let repo = FakeNotes::new();
        let today = NaiveDate::from_ymd_opt(2026, 11, 25).expect("date");
        let birthday = PartnerBirthday::new(1, 6, None, today).expect("valid");
        repo.set_birthday(OWNER, birthday).await.expect("set");

        let handler = ClearPartnerBirthdayHandler::new(repo.clone());
        handler
            .execute(ClearPartnerBirthdayCommand {
                actor: user(PARTNER),
            })
            .await
            .expect("clearing nothing is fine");
        assert_eq!(repo.birthday_of(OWNER), Some(birthday));

        handler
            .execute(ClearPartnerBirthdayCommand { actor: user(OWNER) })
            .await
            .expect("clear");
        assert_eq!(repo.birthday_of(OWNER), None);
    }
}
