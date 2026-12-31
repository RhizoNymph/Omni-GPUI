//! Typed application descriptions, adaptive planning and transactional state.
//! No renderer, OS clock, filesystem or task executor is required.
mod composition;
pub use composition::*;
pub mod delivery;
mod plan;
mod session;
pub use plan::*;
pub use session::*;
pub type Result<T> = std::result::Result<T, String>;
pub type Key = &'static str;
pub mod media;
