//! Hand-written in-memory fake of `GiftIdeaRepository` for the use-case
//! unit tests. It records every call, so tests can prove that nothing
//! reached storage.

use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::modules::gifts::domain::{
    GiftIdea, GiftIdeaFields, GiftIdeaRepoError, GiftIdeaRepository,
};
use crate::shared::pagination::Page;

#[derive(Default)]
pub struct FakeGiftIdeas {
    ideas: Mutex<Vec<GiftIdea>>,
    calls: Mutex<Vec<&'static str>>,
}

impl FakeGiftIdeas {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Every repository method called so far, in order.
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().expect("calls mutex").clone()
    }

    /// Adds an idea directly, bypassing the use cases.
    pub fn insert(&self, idea: GiftIdea) {
        self.ideas.lock().expect("ideas mutex").push(idea);
    }

    fn record(&self, call: &'static str) {
        self.calls.lock().expect("calls mutex").push(call);
    }

    fn all(&self) -> Vec<GiftIdea> {
        self.ideas.lock().expect("ideas mutex").clone()
    }
}

impl GiftIdeaRepository for Arc<FakeGiftIdeas> {
    async fn list_admin(
        &self,
        search: Option<&str>,
        hidden: Option<bool>,
        page: Page,
    ) -> Result<(Vec<GiftIdea>, i64), GiftIdeaRepoError> {
        self.record("list_admin");
        let mut matching: Vec<GiftIdea> = self
            .all()
            .into_iter()
            .filter(|idea| hidden.is_none_or(|hidden| idea.hidden == hidden))
            .filter(|idea| search.is_none_or(|key| idea.fields.search_text().contains(key)))
            .collect();
        matching.sort_by(|a, b| a.fields.name.cmp(&b.fields.name).then(a.id.cmp(&b.id)));
        let total = i64::try_from(matching.len()).expect("fits");
        let offset = usize::try_from(page.offset()).expect("fits");
        let limit = usize::try_from(page.limit()).expect("fits");
        let items = matching.into_iter().skip(offset).take(limit).collect();
        Ok((items, total))
    }

    async fn get(&self, id: Uuid) -> Result<Option<GiftIdea>, GiftIdeaRepoError> {
        self.record("get");
        Ok(self.all().into_iter().find(|idea| idea.id == id))
    }

    async fn create(&self, fields: &GiftIdeaFields) -> Result<GiftIdea, GiftIdeaRepoError> {
        self.record("create");
        let mut ideas = self.ideas.lock().expect("ideas mutex");
        let idea = GiftIdea {
            id: Uuid::from_u128(ideas.len() as u128 + 1),
            fields: fields.clone(),
            hidden: false,
        };
        ideas.push(idea.clone());
        Ok(idea)
    }

    async fn update(
        &self,
        id: Uuid,
        fields: &GiftIdeaFields,
    ) -> Result<GiftIdea, GiftIdeaRepoError> {
        self.record("update");
        let mut ideas = self.ideas.lock().expect("ideas mutex");
        let idea = ideas
            .iter_mut()
            .find(|idea| idea.id == id)
            .ok_or(GiftIdeaRepoError::NotFound)?;
        idea.fields = fields.clone();
        Ok(idea.clone())
    }

    async fn set_hidden(&self, id: Uuid, hidden: bool) -> Result<GiftIdea, GiftIdeaRepoError> {
        self.record("set_hidden");
        let mut ideas = self.ideas.lock().expect("ideas mutex");
        let idea = ideas
            .iter_mut()
            .find(|idea| idea.id == id)
            .ok_or(GiftIdeaRepoError::NotFound)?;
        idea.hidden = hidden;
        Ok(idea.clone())
    }

    async fn visible(&self) -> Result<Vec<GiftIdea>, GiftIdeaRepoError> {
        self.record("visible");
        Ok(self.all().into_iter().filter(|idea| !idea.hidden).collect())
    }
}
