use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::answer_gift::AnswerGiftCommand;
use crate::modules::gifts::application::occasion_context::{
    OccasionContextBuilder, WRITE_ATTEMPTS, parse_occasion,
};
use crate::modules::gifts::domain::{
    GiftAnswer, GiftOccasionRepoError, GiftOccasionRepository, OccasionKind,
};
use crate::modules::partner_notes::domain::PartnerNoteRepository;
use crate::shared::error::FieldErrors;

/// The answer codes of the API: the stored answers plus "dismiss".
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Stored(GiftAnswer),
    Dismiss,
}

impl Answer {
    fn parse(raw: &str) -> Option<Self> {
        if raw == "dismiss" {
            return Some(Self::Dismiss);
        }
        raw.parse().ok().map(Self::Stored)
    }

    /// "Không" and "Sẵn sàng rồi" answer a reminder, and only calendar
    /// occasions have reminders (P50).
    fn answers_a_reminder(self) -> bool {
        matches!(self, Self::Dismiss | Self::Stored(GiftAnswer::Ready))
    }
}

pub struct AnswerGiftHandler<N, C, D, O> {
    context: OccasionContextBuilder<N, C, D, O>,
}

impl<N, C, D, O> AnswerGiftHandler<N, C, D, O>
where
    N: PartnerNoteRepository,
    C: CoupleRepository,
    D: DatePlanRepository,
    O: GiftOccasionRepository,
{
    pub fn new(context: OccasionContextBuilder<N, C, D, O>) -> Self {
        Self { context }
    }

    /// `Validation`: `occasion`: `invalid` for a key that cannot be read;
    /// `answer`: `invalid_choice` for an unknown answer, `invalid` for
    /// `dismiss` or `ready` on a plan or casual key (checked from the key
    /// alone, before any lookup). Then `NotFound` / `PlanClosed` for an
    /// occasion the user does not have, and `NoSuggestion` for `chosen`
    /// while no gift is being shown.
    ///
    /// `chosen`, `self` and `none` follow the plan rule (P49): on a
    /// calendar occasion that falls on a plan's day they answer the plan,
    /// where its suggestions are, and replace a gift chosen earlier under
    /// either key of that evening. `dismiss` and `ready` stay on the
    /// calendar occasion, whose reminder they answer. `ready` never
    /// replaces an earlier answer.
    pub async fn execute(&self, command: AnswerGiftCommand) -> Result<(), GiftsError> {
        let key = parse_occasion(&command.occasion);
        let answer = Answer::parse(&command.answer);
        let mut fields = match &key {
            Err(GiftsError::Validation(fields)) => fields.clone(),
            _ => FieldErrors::new(),
        };
        match answer {
            None => {
                fields.insert("answer".to_owned(), vec!["invalid_choice".to_owned()]);
            }
            Some(answer) if answer.answers_a_reminder() => {
                if let Ok(key) = &key
                    && matches!(key.kind(), OccasionKind::Plan(_) | OccasionKind::Casual)
                {
                    fields.insert("answer".to_owned(), vec!["invalid".to_owned()]);
                }
            }
            Some(_) => {}
        }
        if !fields.is_empty() {
            return Err(GiftsError::Validation(fields));
        }
        let (Ok(key), Some(answer)) = (key, answer) else {
            return Err(GiftsError::field("answer", "invalid_choice"));
        };

        let actor = command.actor;
        let user_id = actor.user_id;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let now = self.context.now();
            let occasions = self.context.occasions();
            let result = match answer {
                Answer::Dismiss => {
                    let context = self.context.build_calendar(actor, key, now).await?;
                    occasions
                        .dismiss(user_id, context.couple_id, &context.key, now)
                        .await
                }
                Answer::Stored(GiftAnswer::Ready) => {
                    let context = self.context.build_calendar(actor, key, now).await?;
                    occasions
                        .answer(
                            user_id,
                            context.couple_id,
                            &context.key,
                            &[],
                            GiftAnswer::Ready,
                            now,
                        )
                        .await
                }
                Answer::Stored(stored) => {
                    let context = self.context.build(actor, key, now).await?;
                    occasions
                        .answer(
                            user_id,
                            context.couple_id,
                            &context.key,
                            &context.same_evening,
                            stored,
                            now,
                        )
                        .await
                }
            };
            match result {
                Err(GiftOccasionRepoError::CoupleChanged) if attempt < WRITE_ATTEMPTS => {}
                result => return Ok(result?),
            }
        }
    }
}
