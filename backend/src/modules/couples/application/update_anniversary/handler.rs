use std::sync::Arc;

use chrono::NaiveDate;

use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::error::{ANNIVERSARY_FIELD, OUT_OF_RANGE};
use crate::modules::couples::application::update_anniversary::UpdateAnniversaryCommand;
use crate::modules::couples::domain::{CoupleRepository, CoupleView};
use crate::shared::clock::Clock;
use crate::shared::time::vn_today;

/// No anniversary before 1 January 1950 (P24).
pub const EARLIEST_ANNIVERSARY: NaiveDate = match NaiveDate::from_ymd_opt(1950, 1, 1) {
    Some(date) => date,
    None => panic!("1950-01-01 is a valid date"),
};

pub struct UpdateAnniversaryHandler<R> {
    couples: R,
    clock: Arc<dyn Clock>,
}

impl<R: CoupleRepository> UpdateAnniversaryHandler<R> {
    pub fn new(couples: R, clock: Arc<dyn Clock>) -> Self {
        Self { couples, clock }
    }

    /// Either partner may set or clear it. A date after today (Vietnam time)
    /// or before 1950 is `anniversary_on: out_of_range`, checked before
    /// storage; `NotLinked` when the actor has no couple.
    pub async fn execute(
        &self,
        command: UpdateAnniversaryCommand,
    ) -> Result<CoupleView, CouplesError> {
        if let Some(date) = command.anniversary_on {
            let today = vn_today(self.clock.now());
            if date > today || date < EARLIEST_ANNIVERSARY {
                return Err(CouplesError::field(ANNIVERSARY_FIELD, OUT_OF_RANGE));
            }
        }
        self.couples
            .set_anniversary(command.actor.user_id, command.anniversary_on)
            .await?
            .ok_or(CouplesError::NotLinked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, Call, FakeCouples, an_with_bo, clock_at, t0, user,
    };

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    fn command(anniversary_on: Option<NaiveDate>) -> UpdateAnniversaryCommand {
        UpdateAnniversaryCommand {
            actor: user(AN),
            anniversary_on,
        }
    }

    fn assert_out_of_range(error: CouplesError) {
        let CouplesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields[ANNIVERSARY_FIELD], [OUT_OF_RANGE]);
    }

    #[tokio::test]
    async fn update_anniversary_rejects_tomorrow_in_vietnam_time() {
        // 17:30 UTC on 26 November is 00:30 on 27 November in Vietnam.
        let clock = clock_at("2026-11-26T17:30:00Z".parse().expect("valid timestamp"));
        let repo = FakeCouples::linked(an_with_bo());
        let handler = UpdateAnniversaryHandler::new(repo.clone(), clock);

        let view = handler
            .execute(command(Some(date(2026, 11, 27))))
            .await
            .expect("today in Vietnam");
        assert_eq!(view.anniversary_on, Some(date(2026, 11, 27)));

        assert_out_of_range(
            handler
                .execute(command(Some(date(2026, 11, 28))))
                .await
                .expect_err("tomorrow in Vietnam"),
        );
        assert_eq!(
            repo.calls(),
            [Call::SetAnniversary(AN, Some(date(2026, 11, 27)))],
            "the rejected date never reached storage"
        );
    }

    #[tokio::test]
    async fn rejects_dates_before_1950_and_accepts_the_first_day() {
        let repo = FakeCouples::linked(an_with_bo());
        let handler = UpdateAnniversaryHandler::new(repo.clone(), clock_at(t0()));
        assert_out_of_range(
            handler
                .execute(command(Some(date(1949, 12, 31))))
                .await
                .expect_err("before 1950"),
        );
        let view = handler
            .execute(command(Some(date(1950, 1, 1))))
            .await
            .expect("1950-01-01 is allowed");
        assert_eq!(view.anniversary_on, Some(EARLIEST_ANNIVERSARY));
    }

    #[tokio::test]
    async fn clears_with_none_and_needs_a_couple() {
        let repo = FakeCouples::linked(an_with_bo());
        let view = UpdateAnniversaryHandler::new(repo.clone(), clock_at(t0()))
            .execute(command(None))
            .await
            .expect("clear");
        assert_eq!(view.anniversary_on, None);

        let single = FakeCouples::new();
        let error = UpdateAnniversaryHandler::new(single, clock_at(t0()))
            .execute(command(Some(date(2024, 2, 14))))
            .await
            .expect_err("not linked");
        assert!(matches!(error, CouplesError::NotLinked), "{error:?}");
    }
}
