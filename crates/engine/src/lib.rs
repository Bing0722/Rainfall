//! Download scheduling, transfer and disk coordination.
mod planner;
pub use planner::SegmentPlanner;
pub mod transfer;
pub mod writer;
