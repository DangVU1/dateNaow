use std::fmt;
use std::net::IpAddr;

use crate::shared::actor::Actor;

/// The redeemer is the actor, taken from the access token.
pub struct RedeemInviteCommand {
    pub actor: Actor,
    /// The code as typed, before any parsing.
    pub code: String,
    pub client_ip: IpAddr,
}

/// Written by hand so neither the typed code nor the address is printed.
impl fmt::Debug for RedeemInviteCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedeemInviteCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
