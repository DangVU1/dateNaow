use uuid::Uuid;

use crate::modules::couples::application::CouplesError;
use crate::modules::couples::domain::{CoupleRepository, PartnerNickname};

pub struct GetMyNicknameForPartnerHandler<R> {
    couples: R,
}

impl<R: CoupleRepository> GetMyNicknameForPartnerHandler<R> {
    pub fn new(couples: R) -> Self {
        Self { couples }
    }

    /// The nickname `user_id` gave the partner in `couple_id`, or `None`.
    /// `user_id` must come from the authenticated actor, never from a
    /// client. Only the user's own nickname, and only while the user is an
    /// active member of that very couple: a plan of an earlier couple shows
    /// none, even after linking again (DECISIONS #34).
    pub async fn execute(
        &self,
        user_id: Uuid,
        couple_id: Uuid,
    ) -> Result<Option<String>, CouplesError> {
        Ok(self
            .couples
            .nickname_for_partner(user_id, couple_id)
            .await?
            .map(PartnerNickname::into_string))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, COUPLE, Call, FakeCouples, an_with_bo,
    };
    use crate::modules::couples::domain::CoupleView;

    fn gau() -> PartnerNickname {
        PartnerNickname::parse("Gấu").expect("valid").expect("some")
    }

    #[tokio::test]
    async fn returns_the_users_nickname_in_that_couple_only() {
        let repo = FakeCouples::linked(CoupleView {
            partner_nickname: Some(gau()),
            ..an_with_bo()
        });
        let handler = GetMyNicknameForPartnerHandler::new(repo.clone());
        assert_eq!(
            handler.execute(AN, COUPLE).await.expect("read"),
            Some("Gấu".to_owned())
        );
        let earlier_couple = Uuid::from_u128(0xC1);
        assert_eq!(
            handler.execute(AN, earlier_couple).await.expect("read"),
            None
        );
        assert_eq!(
            repo.calls(),
            [
                Call::NicknameForPartner(AN, COUPLE),
                Call::NicknameForPartner(AN, earlier_couple),
            ]
        );
    }

    #[tokio::test]
    async fn none_without_a_nickname_or_a_couple() {
        let unnamed = GetMyNicknameForPartnerHandler::new(FakeCouples::linked(an_with_bo()));
        assert_eq!(unnamed.execute(AN, COUPLE).await.expect("read"), None);
        let single = GetMyNicknameForPartnerHandler::new(FakeCouples::new());
        assert_eq!(single.execute(AN, COUPLE).await.expect("read"), None);
    }
}
