use uuid::Uuid;

use crate::modules::text_analysis::application::create_keyword::KeywordInput;
use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct UpdateKeywordCommand {
    pub actor: Actor,
    pub id: Uuid,
    pub input: KeywordInput,
}
