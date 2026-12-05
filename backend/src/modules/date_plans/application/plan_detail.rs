//! What one person sees of a plan (`PlanDetail`, P31-P35, P43), built in one
//! place so that every use case answering with a plan applies the same
//! privacy rules:
//!
//! - the gift budget is the viewer's own, never the partner's (P32);
//! - locations are flags only, never coordinates or areas (P33);
//! - the partner area of a surprise plan is shown to its creator only (the
//!   only person who sees a surprise plan);
//! - people are `Me` / `Partner`, never user ids;
//! - `partner_label` is the viewer's own nickname for the partner, on a
//!   together plan of a couple the viewer is still in (DECISIONS #34).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::domain::{
    CancelReason, ChatItem, CustomPlace, DatePlan, DatePlanRepository, ItemContent, Mode, Pick,
    PlanStatus, QuickReply, SystemEvent, Viewer,
};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::{Place, PlaceRepository};

/// Who wrote a line or proposed a pick, from the viewer's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    Me,
    Partner,
}

impl Author {
    fn of(user_id: Uuid, viewer_id: Uuid) -> Self {
        if user_id == viewer_id {
            Self::Me
        } else {
            Self::Partner
        }
    }
}

/// What a line shows.
#[derive(Clone, PartialEq)]
pub enum ItemBody {
    /// A catalogue place card. `None` only if the place cannot be read,
    /// which the foreign key rules out. A hidden place is still shown,
    /// dimmed (`hidden`, P35).
    Place(Option<Place>),
    Custom(CustomPlace),
    QuickReply(QuickReply),
    System(SystemEvent),
}

/// One chat line as the viewer sees it.
#[derive(Clone, PartialEq)]
pub struct ItemView {
    pub id: Uuid,
    pub seq: i32,
    /// `None` once the author's account is gone.
    pub author: Option<Author>,
    pub body: ItemBody,
    pub created_at: DateTime<Utc>,
}

/// Written by hand: the id, place in the chat, author and kind of line,
/// never a place or custom text (P43).
impl fmt::Debug for ItemView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match &self.body {
            ItemBody::Place(_) => "Place",
            ItemBody::Custom(_) => "Custom",
            ItemBody::QuickReply(_) => "QuickReply",
            ItemBody::System(_) => "System",
        };
        f.debug_struct("ItemView")
            .field("id", &self.id)
            .field("seq", &self.seq)
            .field("author", &self.author)
            .field("kind", &kind)
            .finish_non_exhaustive()
    }
}

/// The pending pick as the viewer sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingPickView {
    pub id: Uuid,
    pub item_id: Uuid,
    pub proposed_by: Author,
}

impl PendingPickView {
    /// `pick` as `viewer_id` sees it.
    pub fn of(pick: &Pick, viewer_id: Uuid) -> Self {
        Self {
            id: pick.id,
            item_id: pick.item_id,
            proposed_by: Author::of(pick.proposer_id, viewer_id),
        }
    }
}

/// A plan as one person may see it.
///
/// `Debug` is written by hand: only the id, mode and status (P43).
#[derive(Clone, PartialEq)]
pub struct PlanDetail {
    pub id: Uuid,
    pub mode: Mode,
    pub starts_at: DateTime<Utc>,
    pub outing_budget_vnd: i64,
    pub status: PlanStatus,
    pub cancel_reason: Option<CancelReason>,
    /// The viewer's own gift budget (P32).
    pub my_gift_budget_vnd: Option<i64>,
    /// The viewer's own private nickname for the partner (DECISIONS #34):
    /// together plans of the viewer's current couple only, else `None`.
    pub partner_label: Option<String>,
    /// Surprise plans only (whose only viewer is the creator).
    pub partner_area: Option<String>,
    pub my_location_set: bool,
    /// Together plans only: whether the partner has shared a location (P33).
    pub partner_location_set: Option<bool>,
    pub items: Vec<ItemView>,
    pub pending_pick: Option<PendingPickView>,
    pub confirmed_item_id: Option<Uuid>,
}

impl fmt::Debug for PlanDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanDetail")
            .field("id", &self.id)
            .field("mode", &self.mode)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// Builds `PlanDetail`s: reads the viewer's gift budget, the location
/// flags, the lines and the pending pick, and resolves catalogue cards in
/// one batch through `PlaceCatalog` (no join into `places`, P44).
pub struct PlanDetails<R, P> {
    plans: R,
    catalog: Arc<PlaceCatalog<P>>,
}

impl<R: DatePlanRepository, P: PlaceRepository> PlanDetails<R, P> {
    pub fn new(plans: R, catalog: Arc<PlaceCatalog<P>>) -> Self {
        Self { plans, catalog }
    }

    /// The detail of `plan` for `viewer_id`, who may see it as `viewer`
    /// (checked by the caller).
    ///
    /// Every use case that answers with a plan builds it here, so each of
    /// them carries the same `partner_label`. It is read through `couples`
    /// (`nicknames`, P44: no new trait between modules) for the plan's own
    /// couple, so a plan of an earlier couple shows none; a surprise plan,
    /// or one without a couple, never asks.
    pub async fn build<C: CoupleRepository>(
        &self,
        plan: DatePlan,
        viewer: Viewer,
        viewer_id: Uuid,
        nicknames: &GetMyNicknameForPartnerHandler<C>,
    ) -> Result<PlanDetail, DatePlansError> {
        let partner_label = match plan.couple_id.filter(|_| plan.mode == Mode::Together) {
            Some(couple_id) => nicknames.execute(viewer_id, couple_id).await?,
            None => None,
        };
        let my_gift = self.plans.my_gift_budget(plan.id, viewer_id).await?;
        let flags = self.plans.location_flags(plan.id, viewer_id).await?;
        // The pending pick is read before the items: a pick's item always
        // exists before the pick, so a card added and proposed between the
        // two reads cannot leave `pending_pick` pointing at a missing item.
        let pending = self.plans.pending_pick(plan.id).await?;
        let items = self.plans.items(plan.id).await?;
        let places = self.places_of(&items).await?;

        // A surprise plan is seen by its creator only; say so here too, so
        // a change to the visibility rule cannot leak the partner area.
        let creator_of_surprise = plan.mode == Mode::Surprise && viewer == Viewer::Creator;
        Ok(PlanDetail {
            id: plan.id,
            mode: plan.mode,
            starts_at: plan.starts_at,
            outing_budget_vnd: plan.outing_budget_vnd,
            status: plan.status,
            cancel_reason: plan.cancel_reason,
            my_gift_budget_vnd: my_gift.map(|budget| budget.vnd()),
            partner_label,
            partner_area: plan.partner_area.filter(|_| creator_of_surprise),
            my_location_set: flags.mine,
            partner_location_set: (plan.mode == Mode::Together).then_some(flags.partner),
            items: items
                .into_iter()
                .map(|item| item_view(item, viewer_id, &places))
                .collect(),
            pending_pick: pending.map(|pick| PendingPickView::of(&pick, viewer_id)),
            confirmed_item_id: plan.confirmed_item_id,
        })
    }

    /// One line as `viewer_id` sees it, its catalogue place resolved
    /// (hidden or not) like in `build`.
    pub async fn item(&self, item: ChatItem, viewer_id: Uuid) -> Result<ItemView, DatePlansError> {
        let places = self.places_of(std::slice::from_ref(&item)).await?;
        Ok(item_view(item, viewer_id, &places))
    }

    /// The catalogue places of the cards, by id, hidden ones included.
    async fn places_of(&self, items: &[ChatItem]) -> Result<HashMap<Uuid, Place>, DatePlansError> {
        let mut ids: Vec<Uuid> = items
            .iter()
            .filter_map(|item| match item.content {
                ItemContent::Place(id) => Some(id),
                _ => None,
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let places = self.catalog.by_ids(&ids).await?;
        Ok(places.into_iter().map(|place| (place.id, place)).collect())
    }
}

fn item_view(item: ChatItem, viewer_id: Uuid, places: &HashMap<Uuid, Place>) -> ItemView {
    let body = match item.content {
        ItemContent::Place(id) => ItemBody::Place(places.get(&id).cloned()),
        ItemContent::Custom(place) => ItemBody::Custom(place),
        ItemContent::QuickReply(reply) => ItemBody::QuickReply(reply),
        ItemContent::System(event) => ItemBody::System(event),
    };
    ItemView {
        id: item.id,
        seq: item.seq,
        author: item.author_id.map(|id| Author::of(id, viewer_id)),
        body,
        created_at: item.created_at,
    }
}
