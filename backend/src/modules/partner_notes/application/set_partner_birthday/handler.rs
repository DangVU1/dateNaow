use std::sync::Arc;

use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::set_partner_birthday::SetPartnerBirthdayCommand;
use crate::modules::partner_notes::domain::{PartnerBirthday, PartnerNoteRepository};
use crate::shared::clock::Clock;
use crate::shared::time::vn_today;

pub struct SetPartnerBirthdayHandler<R> {
    notes: R,
    clock: Arc<dyn Clock>,
}

impl<R: PartnerNoteRepository> SetPartnerBirthdayHandler<R> {
    pub fn new(notes: R, clock: Arc<dyn Clock>) -> Self {
        Self { notes, clock }
    }

    /// `Validation` (`date: invalid_date`, `year: year_out_of_range`)
    /// without touching storage.
    pub async fn execute(
        &self,
        command: SetPartnerBirthdayCommand,
    ) -> Result<PartnerBirthday, PartnerNotesError> {
        let today = vn_today(self.clock.now());
        let birthday = PartnerBirthday::new(command.day, command.month, command.year, today)
            .map_err(PartnerNotesError::Validation)?;
        self.notes
            .set_birthday(command.actor.user_id, birthday)
            .await?;
        Ok(birthday)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        FakeNotes, OWNER, PARTNER, user,
    };

    struct FixedClock(DateTime<Utc>);

    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    /// 2026-11-25T17:30Z is already 26 November in Vietnam.
    fn clock() -> Arc<dyn Clock> {
        Arc::new(FixedClock(
            "2026-11-25T17:30:00Z".parse().expect("valid timestamp"),
        ))
    }

    fn command(day: i16, month: i16, year: Option<i16>) -> SetPartnerBirthdayCommand {
        SetPartnerBirthdayCommand {
            actor: user(OWNER),
            day,
            month,
            year,
        }
    }

    #[tokio::test]
    async fn stores_the_birthday_for_the_actor_only() {
        let repo = FakeNotes::new();
        let birthday = SetPartnerBirthdayHandler::new(repo.clone(), clock())
            .execute(command(26, 11, Some(2026)))
            .await
            .expect("today in Vietnam is not in the future");
        assert_eq!(repo.birthday_of(OWNER), Some(birthday));
        assert_eq!(repo.birthday_of(PARTNER), None);
        assert_eq!(repo.calls(), [("set_birthday", OWNER)]);
    }

    #[tokio::test]
    async fn invalid_date_is_not_stored() {
        let repo = FakeNotes::new();
        let error = SetPartnerBirthdayHandler::new(repo.clone(), clock())
            .execute(command(27, 11, Some(2026)))
            .await
            .expect_err("tomorrow in Vietnam");
        let PartnerNotesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields["year"], ["year_out_of_range"]);
        assert!(repo.calls().is_empty());
    }
}
