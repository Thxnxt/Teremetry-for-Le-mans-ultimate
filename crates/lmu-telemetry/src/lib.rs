//! LMU native shared memory (`LMU_Data`): layout, safe copy, verification, decode.
//! No Tauri dependency, so `lmu-diag` and the tests run on their own.

pub mod decode;
pub mod session;
pub mod engine;
pub mod lap;
pub mod frame;
#[rustfmt::skip]
pub mod layout;
pub mod mock;
pub mod race;
pub mod source;
pub mod verify;

pub use engine::Engine;
pub use frame::{Message, State};
