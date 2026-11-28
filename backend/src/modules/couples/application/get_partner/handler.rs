use uuid::Uuid;

use crate::modules::couples::application::CouplesError;
use crate::modules::couples::domain::CoupleRepository;

/// The user's active couple and partner. Ids only: callers load what they
/// are allowed to show themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartnerLink {
    pub couple_id: Uuid,
    pub partner_id: Uuid,
}

pub struct GetPartnerHandler<R> {
    couples: R,
}

impl<R: CoupleRepository> GetPartnerHandler<R> {
    pub fn new(couples: R) -> Self {
        Self { couples }
    }

    /// `user_id` must come from the authenticated actor, never from a client.
    /// `None` when the user is not linked.
    pub async fn execute(&self, user_id: Uuid) -> Result<Option<PartnerLink>, CouplesError> {
        Ok(self
            .couples
            .partner_of(user_id)
            .await?
            .map(|(couple_id, partner_id)| PartnerLink {
                couple_id,
                partner_id,
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, BO, COUPLE, Call, FakeCouples, an_with_bo,
    };

    #[tokio::test]
    async fn returns_the_partner_of_a_linked_user_and_none_when_single() {
        let repo = FakeCouples::linked(an_with_bo());
        let link = GetPartnerHandler::new(repo.clone())
            .execute(AN)
            .await
            .expect("partner");
        assert_eq!(
            link,
            Some(PartnerLink {
                couple_id: COUPLE,
                partner_id: BO,
            })
        );
        assert_eq!(repo.calls(), [Call::PartnerOf(AN)]);

        let single = GetPartnerHandler::new(FakeCouples::new())
            .execute(AN)
            .await
            .expect("no partner");
        assert_eq!(single, None);
    }
}
