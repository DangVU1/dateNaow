use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::error::{NICKNAME_FIELD, TOO_LONG};
use crate::modules::couples::application::set_partner_nickname::SetPartnerNicknameCommand;
use crate::modules::couples::domain::{CoupleRepository, CoupleView, PartnerNickname};

pub struct SetPartnerNicknameHandler<R> {
    couples: R,
}

impl<R: CoupleRepository> SetPartnerNicknameHandler<R> {
    pub fn new(couples: R) -> Self {
        Self { couples }
    }

    /// Cleans the nickname (`clean_user_line`); `None`, `""` or a blank one
    /// clears it. Over 30 characters after cleaning is `nickname: too_long`,
    /// checked before storage. Writes only the actor's own row of the active
    /// couple, so the partner never sees it; `NotLinked` when the actor has
    /// no couple. Sends no date plan signal: a private change shows nothing
    /// to the partner (P42).
    pub async fn execute(
        &self,
        command: SetPartnerNicknameCommand,
    ) -> Result<CoupleView, CouplesError> {
        let nickname = match command.nickname.as_deref() {
            Some(raw) => PartnerNickname::parse(raw)
                .map_err(|_| CouplesError::field(NICKNAME_FIELD, TOO_LONG))?,
            None => None,
        };
        self.couples
            .set_partner_nickname(command.actor.user_id, nickname.as_ref())
            .await?
            .ok_or(CouplesError::NotLinked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, Call, FakeCouples, an_with_bo, user,
    };
    use crate::modules::couples::domain::MAX_NICKNAME_CHARS;

    fn command(nickname: Option<&str>) -> SetPartnerNicknameCommand {
        SetPartnerNicknameCommand {
            actor: user(AN),
            nickname: nickname.map(str::to_owned),
        }
    }

    fn nickname_of(view: &CoupleView) -> Option<&str> {
        view.partner_nickname.as_ref().map(PartnerNickname::as_str)
    }

    #[tokio::test]
    async fn stores_the_cleaned_nickname_for_the_actor_and_returns_the_couple() {
        let repo = FakeCouples::linked(an_with_bo());
        let view = SetPartnerNicknameHandler::new(repo.clone())
            .execute(command(Some("  Gấu\t\u{200B}con ")))
            .await
            .expect("set");
        assert_eq!(nickname_of(&view), Some("Gấu con"));
        assert_eq!(view.partner_id, an_with_bo().partner_id);
        assert_eq!(
            repo.calls(),
            [Call::SetPartnerNickname(AN, Some("Gấu con".to_owned()))]
        );
    }

    #[tokio::test]
    async fn none_empty_and_blank_clear_it() {
        let repo = FakeCouples::linked(an_with_bo());
        let handler = SetPartnerNicknameHandler::new(repo.clone());
        for raw in [None, Some(""), Some(" \u{FEFF}\n ")] {
            handler.execute(command(Some("Gấu"))).await.expect("set");
            let view = handler.execute(command(raw)).await.expect("clear");
            assert_eq!(nickname_of(&view), None, "{raw:?}");
            assert_eq!(
                repo.calls().last(),
                Some(&Call::SetPartnerNickname(AN, None)),
                "{raw:?}"
            );
        }
    }

    #[tokio::test]
    async fn rejects_31_characters_before_storage() {
        let repo = FakeCouples::linked(an_with_bo());
        let handler = SetPartnerNicknameHandler::new(repo.clone());
        let max = "ữ".repeat(MAX_NICKNAME_CHARS);
        let view = handler
            .execute(command(Some(&max)))
            .await
            .expect("30 chars");
        assert_eq!(nickname_of(&view), Some(max.as_str()));

        let error = handler
            .execute(command(Some(&"ữ".repeat(MAX_NICKNAME_CHARS + 1))))
            .await
            .expect_err("31 chars");
        let CouplesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields[NICKNAME_FIELD], [TOO_LONG]);
        assert_eq!(
            repo.calls(),
            [Call::SetPartnerNickname(AN, Some(max))],
            "the rejected nickname never reached storage"
        );
    }

    #[tokio::test]
    async fn needs_a_couple() {
        for nickname in [Some("Gấu"), None] {
            let error = SetPartnerNicknameHandler::new(FakeCouples::new())
                .execute(command(nickname))
                .await
                .expect_err("not linked");
            assert!(matches!(error, CouplesError::NotLinked), "{error:?}");
        }
    }

    #[test]
    fn command_debug_hides_the_nickname() {
        let debug = format!("{:?}", command(Some("Gấu bí mật")));
        assert!(!debug.contains("Gấu"), "{debug}");
    }
}
