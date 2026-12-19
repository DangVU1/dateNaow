//! Use case: what the cat says when a page opens (spec §7.3, P50, P51,
//! P53, P57), one bubble per call, worked out from the caller's own data
//! at that moment (no background job):
//! - home page: (1) the late reminder of the nearest calendar occasion
//!   that has one due, (2) the nearest early reminder, (3) the random gift
//!   suggestion of the upcoming plan whose appearance is due earliest, (4)
//!   nothing;
//! - a plan's page: only that plan's random gift suggestion.
//!
//! Each bubble is stored as shown before it is returned (`mark_reminder`,
//! `record_appearance`), and a store that finds it already shown (another
//! tab, at the same moment) moves on to the next candidate, so one
//! occasion is never shown twice (Review Focus 5). Nothing here tells the
//! partner or the plan's WebSocket (P63): the handler holds no
//! `PlanEvents`.

mod command;
mod handler;

pub use command::{CatBubble, NextCatBubbleCommand};
pub use handler::NextCatBubbleHandler;
