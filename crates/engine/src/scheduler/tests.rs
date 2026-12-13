use super::*;
use std::sync::Mutex;

#[derive(Clone, Default)]
struct Store(Arc<Mutex<Vec<TaskRecord>>>, bool);
impl TaskStore for Store {
    fn load(&mut self) -> Result<Vec<TaskRecord>, Fault> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&mut self, tasks: &[TaskRecord]) -> Result<(), Fault> {
        if self.1 && tasks.iter().any(|t| t.state == Paused) {
            return Err(Fault::Storage);
        }
        *self.0.lock().unwrap() = tasks.to_vec();
        Ok(())
    }
    fn clean_exit(&mut self, _: i64) -> Result<(), Fault> {
        Ok(())
    }
}
fn spec() -> Spec {
    Spec {
        url: "http://127.0.0.1/".into(),
        directory: std::env::temp_dir().display().to_string(),
        name: String::new(),
        immediate: false,
    }
}

#[tokio::test]
async fn crash_recovery_is_committed_before_initial_view() {
    let store = Store::default();
    let mut t = TaskRecord::queued(1, 0, spec().url, spec().directory, "a".into());
    transition(&mut t, Probing);
    transition(&mut t, Downloading);
    t.segments.acknowledge(0, 17).unwrap();
    store.0.lock().unwrap().push(t);
    let (handle, inbox, mut events) = channels();
    let work = tokio::spawn(inbox.run(Ok(store.clone())));
    let Some(Event::Loaded(rows)) = events.recv().await else {
        panic!()
    };
    assert_eq!(rows[0].state, Paused);
    assert_eq!(rows[0].segments.downloaded(), 17);
    assert_eq!(rows, *store.0.lock().unwrap());
    handle.shutdown();
    work.await.unwrap();
}

#[tokio::test]
async fn rejected_transaction_never_acknowledges_pause() {
    let store = Store(Arc::default(), true);
    let (handle, inbox, mut events) = channels();
    let work = tokio::spawn(inbox.run(Ok(store.clone())));
    handle.create(spec()).unwrap();
    assert!(matches!(events.recv().await, Some(Event::Loaded(_))));
    assert!(matches!(
        events.recv().await,
        Some(Event::Error(Fault::Storage))
    ));
    assert!(store.0.lock().unwrap().is_empty());
    work.await.unwrap();
}

#[test]
fn control_remains_available_under_load() {
    let (handle, _inbox, _events) = channels();
    for _ in 0..64 {
        handle.create(spec()).unwrap()
    }
    assert_eq!(handle.create(spec()), Err(Fault::Full));
    handle.pause(1).unwrap();
    handle.shutdown();
}

#[tokio::test]
async fn capped_queue_never_preempts_and_orders_by_priority_then_fifo() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    assert_eq!(handle.set_parallel(0), Err(Fault::Invalid));
    assert_eq!(handle.set_parallel(11), Err(Fault::Invalid));
    handle.set_parallel(2).unwrap();
    for priority in [
        Priority::Normal,
        Priority::Low,
        Priority::Low,
        Priority::High,
        Priority::High,
    ] {
        handle
            .create_with_priority(
                Spec {
                    url: format!("http://{}/", listener.local_addr().unwrap()),
                    immediate: true,
                    ..spec()
                },
                priority,
            )
            .unwrap();
    }
    let mut active = std::collections::BTreeSet::new();
    let mut order = Vec::new();
    loop {
        match time::timeout(Duration::from_secs(3), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            Event::Changed(t) if t.state == Probing => {
                active.insert(t.id);
                order.push(t.id);
                assert!(active.len() <= 2);
                if order.len() == 5 {
                    break;
                }
                if order.len() > 2 {
                    handle.pause(t.id).unwrap()
                }
            }
            Event::Created(t) if t.id == 5 => handle.pause(1).unwrap(),
            Event::Changed(t) if t.state == Paused => {
                active.remove(&t.id);
            }
            _ => {}
        }
    }
    assert_eq!(order, [1, 2, 4, 5, 3]);
    handle.shutdown();
    job.await.unwrap();
}
