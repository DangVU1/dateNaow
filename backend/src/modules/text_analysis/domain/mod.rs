//! Text-analysis domain: sentence normalisation and price reading.
//! No dependency on Axum, SQLx, tokio or HTTP (CLAUDE.md §3.1).

pub mod services {
    pub mod normalize;
    pub mod price;
}
