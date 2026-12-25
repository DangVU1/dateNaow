//! Integration tests: one test binary for all API and repository tests.
//! Each `#[sqlx::test]` gets its own fresh PostgreSQL database.

#[path = "../common/mod.rs"]
mod common;

mod admin_keywords;
mod auth_refresh_logout;
mod auth_register_login;
mod auth_session_races;
mod cat_next;
mod couple_nickname;
mod couples_link;
mod couples_unlink_prompts;
mod date_plan_chat;
mod date_plan_suggestions;
mod date_plan_ws;
mod date_plans;
mod date_plans_unlink;
mod dev_gift_ideas_seed;
mod dev_places_seed;
mod errors;
mod gift_ideas_admin;
mod gifts_refresh_unlink;
mod gifts_suggestions;
mod gifts_wishes_access;
mod health;
mod me_and_admin;
mod openapi;
mod partner_notes;
mod password_reset;
mod place_photos;
mod places_admin;
mod places_search;
mod privacy_sweep;
mod request_log;
mod text_analysis_dictionary;
mod users_repository;
mod wishes;
