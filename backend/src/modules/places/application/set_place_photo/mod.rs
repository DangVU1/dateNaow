//! Use case (admin): set or remove the photo of a place (P39). One photo per
//! place, JPEG/PNG/WebP recognised by its first bytes, at most 2 MiB, stored
//! as uploaded under a random name (DECISIONS #36).

mod command;
mod handler;

pub use command::SetPlacePhotoCommand;
pub use handler::SetPlacePhotoHandler;
