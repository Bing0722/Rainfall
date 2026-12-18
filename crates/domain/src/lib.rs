//! Task state and segment invariants.
pub use rainfall_core::download_name;
mod state;
pub use state::{TaskState, TaskStateMachine};
mod segments;
pub use segments::{Segment, SegmentError, SegmentMap};
mod route;
pub use route::{RouteOverride, RouteTrace, RouteTransport};
mod record;
pub use record::{LocalFile, Priority, TaskRecord};
