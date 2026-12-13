//! Download scheduling, transfer and disk coordination.
mod planner;
pub use planner::SegmentPlanner;
pub mod target;
pub mod transfer;
pub mod writer;
