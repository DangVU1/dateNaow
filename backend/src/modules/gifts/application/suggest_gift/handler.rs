use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, GIFT_SUGGEST_ACTION, GIFT_SUGGEST_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::occasion_context::{
    OccasionContext, OccasionContextBuilder, WRITE_ATTEMPTS, parse_occasion,
};
use crate::modules::gifts::application::suggest_gift::{GiftSuggestion, SuggestGiftCommand};
use crate::modules::gifts::domain::services::selection;
use crate::modules::gifts::domain::{
    GiftIdeaRepository, GiftOccasionRepoError, GiftOccasionRepository, GiftWeights, SelectionInput,
    WishCandidate,
};
use crate::modules::partner_notes::application::get_partner_tags::{
    GetPartnerTagsHandler, GetPartnerTagsQuery,
};
use crate::modules::partner_notes::domain::PartnerNoteRepository;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::modules::wishes::application::get_wishes_for_giver::{
    GetWishesForGiverHandler, GetWishesForGiverQuery,
};
use crate::modules::wishes::domain::WishRepository;
use crate::shared::actor::Actor;

pub struct SuggestGiftHandler<N, C, D, O, I, W, K, U, A: AttemptRepository> {
    context: OccasionContextBuilder<N, C, D, O>,
    ideas: I,
    wishes: Arc<GetWishesForGiverHandler<W, K, U, C>>,
    tags: Arc<GetPartnerTagsHandler<N, K, U>>,
    limiter: AttemptLimiter<A>,
    weights: GiftWeights,
}

impl<N, C, D, O, I, W, K, U, A> SuggestGiftHandler<N, C, D, O, I, W, K, U, A>
where
    N: PartnerNoteRepository,
    C: CoupleRepository,
    D: DatePlanRepository,
    O: GiftOccasionRepository,
    I: GiftIdeaRepository,
    W: WishRepository,
    K: KeywordRepository,
    U: UnrecognizedRepository,
    A: AttemptRepository,
{
    pub fn new(
        context: OccasionContextBuilder<N, C, D, O>,
        ideas: I,
        wishes: Arc<GetWishesForGiverHandler<W, K, U, C>>,
        tags: Arc<GetPartnerTagsHandler<N, K, U>>,
        limiter: AttemptLimiter<A>,
        weights: GiftWeights,
    ) -> Self {
        Self {
            context,
            ideas,
            wishes,
            tags,
            limiter,
            weights,
        }
    }

    /// In order: `Validation` for a key that cannot be read; `NotFound` /
    /// `PlanClosed` for an occasion the user does not have;
    /// `BudgetRequired` without the user's budget; `RateLimited` past 30
    /// suggestions in 10 minutes (the attempt is recorded before anything
    /// is ranked, O13, P60). Then the best gift not shown yet in this round
    /// (`restart`: a new round), stored as the one being shown; `None` when
    /// nothing fits or `MAX_SHOWN` gifts were shown (a new round with
    /// nothing that fits also forgets the gift shown before). A gift chosen
    /// under another key of the same occasion (P49) gets no repeat penalty.
    /// Tells nobody: no `PlanEvents` (P63).
    pub async fn execute(
        &self,
        command: SuggestGiftCommand,
    ) -> Result<Option<GiftSuggestion>, GiftsError> {
        let key = parse_occasion(&command.occasion)?;
        let actor = command.actor;
        let mut context = self.context.build(actor, key, self.context.now()).await?;
        context.budget_vnd.ok_or(GiftsError::BudgetRequired)?;
        self.limiter
            .acquire(&[&[LimitKey::user(
                GIFT_SUGGEST_ACTION,
                actor.user_id,
                GIFT_SUGGEST_PER_USER,
            )]])
            .await?;
        let mut attempt = 0;
        loop {
            attempt += 1;
            match self.suggest(actor, &context, command.restart).await {
                Err(Retry::CoupleChanged) if attempt < WRITE_ATTEMPTS => {
                    context = self.context.build(actor, key, self.context.now()).await?;
                }
                Err(Retry::CoupleChanged) => {
                    return Err(GiftOccasionRepoError::CoupleChanged.into());
                }
                Err(Retry::Failed(error)) => return Err(error),
                Ok(suggestion) => return Ok(suggestion),
            }
        }
    }

    async fn suggest(
        &self,
        actor: Actor,
        context: &OccasionContext,
        restart: bool,
    ) -> Result<Option<GiftSuggestion>, Retry> {
        let budget_vnd = context.budget_vnd.ok_or(GiftsError::BudgetRequired)?;
        let giver_id = actor.user_id;
        // The wish ids stay here: only the analysis goes on.
        let wishes: Vec<WishCandidate> = self
            .wishes
            .execute(GetWishesForGiverQuery { giver_id })
            .await
            .map_err(GiftsError::from)?
            .iter()
            .flat_map(|wish| WishCandidate::from_analysis(&wish.analysis))
            .collect();
        let tags = self
            .tags
            .execute(GetPartnerTagsQuery {
                author_id: giver_id,
            })
            .await
            .map_err(GiftsError::from)?;
        let ideas = self.ideas.visible().await.map_err(GiftsError::from)?;
        let occasions = self.context.occasions();
        let chosen_before = occasions
            .chosen_before(giver_id, context.couple_id, &context.all_keys())
            .await
            .map_err(GiftsError::from)?;
        let ranked = selection::rank(&SelectionInput {
            budget_vnd,
            occasion: context.occasion_tag,
            liked: &tags.liked,
            disliked: &tags.disliked,
            wishes: &wishes,
            ideas: &ideas,
            chosen_before: &chosen_before,
            weights: self.weights,
        });
        let shown = if restart {
            &[][..]
        } else {
            &context.state.shown_keys[..]
        };
        let Some(gift) = selection::next(&ranked, shown) else {
            if restart {
                // A new round in which nothing fits: nothing of the round
                // before stays shown, so "Chốt món này" has nothing to choose.
                occasions
                    .clear_round(giver_id, context.couple_id, &context.key)
                    .await?;
            }
            return Ok(None);
        };
        occasions
            .show(
                giver_id,
                context.couple_id,
                &context.key,
                &gift.key,
                restart,
            )
            .await?;
        Ok(Some(GiftSuggestion {
            gift_name: gift.gift_name.clone(),
            price_min_vnd: gift.price_min_vnd,
            price_max_vnd: gift.price_max_vnd,
            reason: gift.reason.clone(),
        }))
    }
}

/// Why one attempt of `suggest` stopped.
enum Retry {
    /// The user's couple changed in between: build the context again.
    CoupleChanged,
    Failed(GiftsError),
}

impl From<GiftsError> for Retry {
    fn from(error: GiftsError) -> Self {
        Self::Failed(error)
    }
}

impl From<GiftOccasionRepoError> for Retry {
    fn from(error: GiftOccasionRepoError) -> Self {
        match error {
            GiftOccasionRepoError::CoupleChanged => Self::CoupleChanged,
            other => Self::Failed(other.into()),
        }
    }
}
