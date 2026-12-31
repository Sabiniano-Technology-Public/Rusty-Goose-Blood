//! The Rust side of Rusty Goose Blood: [`Part`] runs a program written in Blood or Goose, and
//! [`Ledger`] keeps what happened.
//!
//! Apps don't use [`Part`] directly. `rgb gen` writes a typed client for each part of `app.rgb`.
mod ledger;
mod part;
mod sandbox;

pub use ledger::{Broken, Entry, Ledger, State};
pub use part::{Part, Trouble};
pub use sandbox::available as sandbox_available;
