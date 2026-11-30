use crate::modules::wishes::application::WishesError;
use crate::modules::wishes::application::list_wishes::ListWishesQuery;
use crate::modules::wishes::domain::{Wish, WishRepository};

pub struct ListWishesHandler<R> {
    wishes: R,
}

impl<R: WishRepository> ListWishesHandler<R> {
    pub fn new(wishes: R) -> Self {
        Self { wishes }
    }

    /// The actor's wishes, oldest first. Never anyone else's (P23).
    pub async fn execute(&self, query: ListWishesQuery) -> Result<Vec<Wish>, WishesError> {
        Ok(self.wishes.list(query.actor.user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wishes::application::test_support::{
        ADMIN, FakeWishes, OWNER, PARTNER, admin, user,
    };

    #[tokio::test]
    async fn list_passes_actor_id_as_owner() {
        let repo = FakeWishes::new();
        repo.seed(OWNER, "muốn nến thơm");
        repo.seed(PARTNER, "muốn son");
        let handler = ListWishesHandler::new(repo.clone());

        let own = handler
            .execute(ListWishesQuery { actor: user(OWNER) })
            .await
            .expect("list");
        assert_eq!(
            own.iter().map(|w| w.body.as_str()).collect::<Vec<_>>(),
            ["muốn nến thơm"]
        );

        let admin_view = handler
            .execute(ListWishesQuery { actor: admin() })
            .await
            .expect("list");
        assert!(admin_view.is_empty());

        assert_eq!(repo.calls(), [("list", OWNER), ("list", ADMIN)]);
    }
}
