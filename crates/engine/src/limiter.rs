//! Quotas are consumed only when both buckets can grant a waiting reader bytes.
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::oneshot;

const SCALE: i128 = 1_000_000_000;
const GRANT: usize = 64 * 1024;

#[derive(Default)]
struct Bucket {
    rate: i64,
    credit: i128,
}
impl Bucket {
    fn refill(&mut self, elapsed: Duration) {
        let rate = i128::from(self.rate);
        let capacity = (rate * SCALE / 4).max(SCALE);
        self.credit =
            (self.credit + rate * (elapsed.as_nanos().min(SCALE as u128) as i128)).min(capacity);
    }
    fn available(&self) -> usize {
        if self.rate == 0 {
            GRANT
        } else {
            (self.credit / SCALE).min(GRANT as i128) as usize
        }
    }
    fn spend(&mut self, n: usize) {
        if self.rate > 0 {
            self.credit -= n as i128 * SCALE
        }
    }
}

struct Request {
    bytes: usize,
    reply: oneshot::Sender<usize>,
}
#[derive(Default)]
struct State {
    global: Bucket,
    tasks: HashMap<i64, Bucket>,
    waiting: HashMap<i64, VecDeque<Request>>,
    turn: VecDeque<i64>,
}

impl State {
    fn dispatch(&mut self) {
        let mut blocked = 0;
        while blocked < self.turn.len() && self.global.available() > 0 {
            let Some(id) = self.turn.pop_front() else {
                break;
            };
            let Some(queue) = self.waiting.get_mut(&id) else {
                continue;
            };
            queue.retain(|r| !r.reply.is_closed());
            let available = self
                .tasks
                .get(&id)
                .map_or(GRANT, Bucket::available)
                .min(self.global.available());
            if available > 0
                && let Some(r) = queue.pop_front()
            {
                let count = available.min(r.bytes);
                if r.reply.send(count).is_ok() {
                    self.global.spend(count);
                    if let Some(bucket) = self.tasks.get_mut(&id) {
                        bucket.spend(count)
                    }
                }
                blocked = 0;
            } else {
                blocked += 1
            }
            if queue.is_empty() {
                self.waiting.remove(&id);
            } else {
                self.turn.push_back(id)
            }
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Limiter(Arc<Mutex<State>>);
impl Limiter {
    pub fn set(&self, id: Option<i64>, rate: i64) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let bucket = Bucket { rate, credit: 0 };
        match id {
            None => state.global = bucket,
            Some(id) if rate == 0 => {
                state.tasks.remove(&id);
            }
            Some(id) => {
                state.tasks.insert(id, bucket);
            }
        }
        state.dispatch();
    }
    pub fn tick(&self, elapsed: Duration) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.global.refill(elapsed);
        for bucket in state.tasks.values_mut() {
            bucket.refill(elapsed)
        }
        state.dispatch();
    }
    pub async fn grant(
        &self,
        id: i64,
        bytes: usize,
    ) -> Result<usize, crate::transfer::TransferError> {
        let receipt = {
            let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if state.global.rate == 0 && !state.tasks.contains_key(&id) {
                return Ok(bytes.min(GRANT));
            }
            let (reply, receipt) = oneshot::channel();
            if !state.waiting.contains_key(&id) {
                state.turn.push_back(id)
            }
            state
                .waiting
                .entry(id)
                .or_default()
                .push_back(Request { bytes, reply });
            state.dispatch();
            receipt
        };
        receipt
            .await
            .map_err(|_| crate::transfer::TransferError::Interrupted)
    }
}

#[tokio::test]
async fn fractional_credit_and_live_unlimited_switch() {
    let l = Limiter::default();
    l.set(None, 100);
    l.set(Some(7), 1);
    for _ in 0..9 {
        l.tick(Duration::from_millis(100))
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(1), l.grant(7, 100))
            .await
            .is_err()
    );
    l.tick(Duration::from_millis(100));
    assert_eq!(l.grant(7, 100).await.unwrap(), 1);
    assert_eq!(l.grant(8, 100).await.unwrap(), 24);
    l.set(None, 0);
    l.set(Some(7), 0);
    assert_eq!(l.grant(7, usize::MAX).await.unwrap(), GRANT);
}
