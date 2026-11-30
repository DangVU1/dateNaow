use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::dismiss_unrecognized::DismissUnrecognizedCommand;
use crate::modules::text_analysis::domain::UnrecognizedRepository;

pub struct DismissUnrecognizedHandler<U> {
    phrases: U,
}

impl<U: UnrecognizedRepository> DismissUnrecognizedHandler<U> {
    pub fn new(phrases: U) -> Self {
        Self { phrases }
    }

    /// `Forbidden` unless the actor is an admin, `NotFound` when no phrase
    /// has this id.
    pub async fn execute(
        &self,
        command: DismissUnrecognizedCommand,
    ) -> Result<(), TextAnalysisError> {
        command.actor.require_admin()?;
        if self.phrases.delete(command.id).await? {
            Ok(())
        } else {
            Err(TextAnalysisError::NotFound)
        }
    }
}
