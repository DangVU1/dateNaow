use crate::modules::wishes::application::WishesError;
use crate::modules::wishes::application::delete_wish::DeleteWishCommand;
use crate::modules::wishes::domain::WishRepository;

pub struct DeleteWishHandler<R> {
    wishes: R,
}

impl<R: WishRepository> DeleteWishHandler<R> {
    pub fn new(wishes: R) -> Self {
        Self { wishes }
    }

    /// `NotFound` when the actor has no wish with this id, admins included
    /// (P23).
    pub async fn execute(&self, command: DeleteWishCommand) -> Result<(), WishesError> {
        if self
            .wishes
            .delete(command.actor.user_id, command.id)
            .await?
        {
            Ok(())
        } else {
            Err(WishesError::NotFound)
        }
    }
}
