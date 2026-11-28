use std::sync::Arc;

use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::get_my_couple::{GetMyCoupleQuery, MyCouple};
use crate::modules::couples::domain::CoupleRepository;
use crate::shared::clock::Clock;

pub struct GetMyCoupleHandler<R> {
    couples: R,
    clock: Arc<dyn Clock>,
}

impl<R: CoupleRepository> GetMyCoupleHandler<R> {
    pub fn new(couples: R, clock: Arc<dyn Clock>) -> Self {
        Self { couples, clock }
    }

    pub async fn execute(&self, query: GetMyCoupleQuery) -> Result<MyCouple, CouplesError> {
        let user_id = query.actor.user_id;
        if let Some(view) = self.couples.active_couple(user_id).await? {
            return Ok(MyCouple::Linked(view));
        }
        let invite = self.couples.open_invite(user_id, self.clock.now()).await?;
        Ok(MyCouple::Single { invite })
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, Call, FakeCouples, an_with_bo, clock_at, t0, user,
    };
    use crate::modules::couples::domain::{InviteCode, OpenInvite};

    fn query() -> GetMyCoupleQuery {
        GetMyCoupleQuery { actor: user(AN) }
    }

    #[tokio::test]
    async fn linked_user_sees_the_couple_and_no_invite_lookup() {
        let repo = FakeCouples::linked(an_with_bo());
        let status = GetMyCoupleHandler::new(repo.clone(), clock_at(t0()))
            .execute(query())
            .await
            .expect("status");
        assert_eq!(status, MyCouple::Linked(an_with_bo()));
        assert_eq!(repo.calls(), [Call::ActiveCouple(AN)]);
    }

    #[tokio::test]
    async fn single_user_sees_the_open_invite_until_it_expires() {
        let repo = FakeCouples::new();
        let invite = OpenInvite {
            code: InviteCode::from_stored("MEO-7K3QXD").expect("canonical"),
            expires_at: t0() + Duration::hours(24),
        };
        repo.set_invite(invite.clone());

        let status = GetMyCoupleHandler::new(repo.clone(), clock_at(t0()))
            .execute(query())
            .await
            .expect("status");
        assert_eq!(
            status,
            MyCouple::Single {
                invite: Some(invite.clone())
            }
        );
        assert_eq!(repo.calls(), [Call::ActiveCouple(AN), Call::OpenInvite(AN)]);

        let later = GetMyCoupleHandler::new(repo, clock_at(invite.expires_at))
            .execute(query())
            .await
            .expect("status");
        assert_eq!(later, MyCouple::Single { invite: None });
    }
}
