#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Queued,
    Probing,
    Downloading,
    Pausing,
    Paused,
    WaitingRetry,
    Verifying,
    Failed,
    Completed,
    Canceled,
}

pub struct TaskStateMachine;

impl TaskStateMachine {
    /// The scheduler handles duplicate commands before checking the transition.
    pub const fn can_transition(from: TaskState, to: TaskState) -> bool {
        use TaskState::*;
        match from {
            Queued => matches!(to, Probing | Paused | Canceled),
            Probing => matches!(to, Downloading | WaitingRetry | Pausing | Failed),
            Downloading => matches!(to, Pausing | WaitingRetry | Verifying | Completed | Failed),
            Pausing => matches!(to, Paused | Canceled | Failed),
            Paused => matches!(to, Queued | Canceled),
            WaitingRetry => matches!(to, Queued | Paused | Canceled | Failed),
            Verifying => matches!(to, Completed | Failed | Queued | Canceled),
            Failed => matches!(to, Queued),
            Completed | Canceled => false,
        }
    }
}

#[test]
fn every_transition_matches_the_spec() {
    use TaskState::*;
    let states = [
        Queued,
        Probing,
        Downloading,
        Pausing,
        Paused,
        WaitingRetry,
        Verifying,
        Failed,
        Completed,
        Canceled,
    ];
    let rows = [
        b"0100100001",
        b"0011010100",
        b"0001011110",
        b"0000100101",
        b"1000000001",
        b"1000100101",
        b"1000000111",
        b"1000000000",
        b"0000000000",
        b"0000000000",
    ];
    for (from, row) in states.into_iter().zip(rows) {
        for (to, &allowed) in states.into_iter().zip(row) {
            assert_eq!(
                TaskStateMachine::can_transition(from, to),
                allowed == b'1',
                "{from:?} -> {to:?}"
            );
        }
    }
}
