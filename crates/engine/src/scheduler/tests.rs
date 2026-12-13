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
