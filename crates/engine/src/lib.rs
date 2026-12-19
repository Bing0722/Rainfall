//! Download scheduling, transfer and disk coordination.
mod limiter;
mod metrics;
pub use metrics::TransferStats;
mod planner;
pub use planner::SegmentPlanner;
pub mod scheduler;
pub mod space;
pub mod target;
pub mod transfer;
pub mod writer;
