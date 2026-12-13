//! Task state and segment invariants.
mod state;
pub use state::{TaskState, TaskStateMachine};
mod segments;
pub use segments::{Segment, SegmentError, SegmentMap};
mod record;
pub use record::TaskRecord;
