use super::*;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Budget {
    failures: VecDeque<time::Instant>,
    segments: HashMap<usize, u8>,
    pub due: Option<time::Instant>,
}

impl Budget {
    pub fn delay(
        &mut self,
        error: &TransferError,
        attempt: u8,
        limit: u8,
        now: time::Instant,
        segment: bool,
    ) -> Result<Duration, &'static str> {
        let indices: &[usize] = match error {
            TransferError::Gaps(indices) => indices,
            TransferError::Throttled(_) => &[],
            _ if segment => &[0],
            _ => &[],
        };
        self.failures
            .retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        self.failures
            .extend(std::iter::repeat_n(now, indices.len().max(1)));
        if self.failures.len() >= 8 {
            return Err("circuit");
        }
        for &index in indices {
            let n = self.segments.entry(index).or_default();
            *n += 1;
            if *n >= 3 {
                return Err("segment");
            }
        }
        if attempt >= limit {
            return Err("exhausted");
        }
        let jitter = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
            % 401;
        let delay = Duration::from_millis((u64::from(800 + jitter) << attempt.min(6)).min(30_000));
        let delay = match error {
            TransferError::Throttled(wait) => delay.max(*wait),
            _ => delay,
        };
        self.due = Some(now.checked_add(delay).ok_or("exhausted")?);
        Ok(delay)
    }
}

#[test]
fn budgets_bound_backoff_segments_and_sliding_window() {
    let mut budget = Budget::default();
    let now = time::Instant::now();
    for i in 0..5 {
        let delay = budget
            .delay(&TransferError::Timeout, i, 5, now, false)
            .unwrap()
            .as_millis();
        assert!(((800 << i)..=(1200 << i)).contains(&delay));
    }
    assert_eq!(
        budget.delay(&TransferError::Timeout, 5, 5, now, false),
        Err("exhausted")
    );
    assert_eq!(
        budget.delay(&TransferError::Gaps(vec![0, 1]), 0, 5, now, true),
        Err("circuit")
    );
    let later = now + Duration::from_secs(60);
    for i in 0..2 {
        budget
            .delay(&TransferError::Gaps(vec![1]), i, 5, later, true)
            .unwrap();
    }
    assert_eq!(
        budget.delay(&TransferError::Gaps(vec![1]), 2, 5, later, true),
        Err("segment")
    );
    assert_eq!(
        Budget::default().delay(&TransferError::Timeout, 0, 0, now, false),
        Err("exhausted")
    );
}
