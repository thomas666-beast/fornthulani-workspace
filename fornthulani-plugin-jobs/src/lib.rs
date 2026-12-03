//! Database-backed background jobs for fornthulani.
//!
//! ```ignore
//! // 1. define
//! #[derive(Serialize, Deserialize)]
//! struct SendWelcome { user_id: i64 }
//! impl Job for SendWelcome {
//!     const NAME: &'static str = "send_welcome";
//!     fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> { /* ... */ Ok(()) }
//! }
//!
//! // 2. register (worker process) and migrate (add `jobs::migrations()` to yours)
//! jobs::register::<SendWelcome>();
//!
//! // 3. dispatch from a controller
//! SendWelcome { user_id: 7 }.pending().delay(30).dispatch()?;
//!
//! // 4. run:  cargo run -- queue:work
//! ```
//!
//! Runs on the ORM's connection: SQLite or PostgreSQL, same schema.
//! Read the README first, especially "Delivery guarantees".

mod backoff;
pub mod cli;
mod config;
mod dispatch;
mod job;
mod schedule;
mod store;
mod util;
mod worker;

pub use backoff::Backoff;
pub use config::{JobsConfig, config, configure};
pub use dispatch::{Batch, Chain, ChainLink, MAX_CHAIN_LEN, NewJob, PendingDispatch, UniqueSpec};
pub use job::{
    Job, JobContext, JobError, JobEvent, UniqueMode, UniqueScope, after_dispatch, app_config,
    before_dispatch, on_failure, on_success, register, registered, set_app_config,
};
pub use schedule::Schedule;
pub use store::{
    ANY_QUEUE, BatchInfo, BatchStatus, QueueStats, clear, find_batch, forget, list_failed,
    migrations, purge, retry, retry_all, set_paused, status,
};
pub use worker::{Worker, WorkerStats};
