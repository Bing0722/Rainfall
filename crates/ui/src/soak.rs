use super::*;
use rainfall_app::desktop::Action;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

pub(super) struct Probe {
    start: Instant,
    duration: Duration,
    closed: Option<i64>,
    requested: bool,
    restored: Option<i64>,
    measuring: Option<Instant>,
    frames: Rc<Cell<u64>>,
}

impl Probe {
    pub fn new(seconds: u64) -> Self {
        Self {
            start: Instant::now(),
            duration: Duration::from_secs(seconds),
            closed: None,
            requested: false,
            restored: None,
            measuring: None,
            frames: Rc::default(),
        }
    }

    pub fn step(
        &mut self,
        current: &Option<(AnyWindowHandle, Entity<Shell>)>,
        desktop: &rainfall_app::desktop::Desktop,
        cx: &mut AsyncApp,
    ) -> Option<Action> {
        if self.closed.is_some()
            && current.is_none()
            && self.start.elapsed() >= Duration::from_secs(2)
        {
            assert!(
                self.start.elapsed() < Duration::from_secs(12),
                "restore timed out"
            );
            if !self.requested {
                self.requested = true;
                desktop.simulate_restore_menu();
                println!("restore menu event sent");
            }
            return None;
        }
        let (window, shell) = current.as_ref()?;
        if self.start.elapsed() < Duration::from_secs(1) {
            return None;
        }
        if let Some(start) = self.measuring {
            if start.elapsed() >= self.duration {
                let rate = self.frames.get() as f64 / start.elapsed().as_secs_f64();
                println!(
                    "elapsed={:.3} frames={} fps={rate:.2}",
                    start.elapsed().as_secs_f64(),
                    self.frames.get()
                );
                return Some(Action::Exit);
            }
            return None;
        }
        window
            .update(cx, |_, w, cx| {
                let table = shell.read(cx).table.clone();
                let list = &table.read(cx).delegate().list;
                assert_eq!(list.count(), 1020);
                let bytes = list.row(0).unwrap().downloaded();
                if let Some(previous) = self.closed {
                    if self.restored.is_none() {
                        assert!(self.requested, "unexpected window restore");
                        assert!(bytes > previous, "missing background progress");
                        self.restored = Some(bytes);
                        println!(
                            "restore rows={} before={previous} after={bytes}",
                            list.count()
                        );
                    } else if self.start.elapsed() >= Duration::from_secs(4) {
                        assert!(Some(bytes) > self.restored, "missing incremental update");
                        self.measuring = Some(Instant::now());
                        frame(w, table.downgrade(), self.frames.clone());
                    }
                } else {
                    self.closed = Some(bytes);
                    w.remove_window();
                }
            })
            .ok();
        None
    }
}

fn frame(w: &Window, table: WeakEntity<TableState<downloads::Downloads>>, frames: Rc<Cell<u64>>) {
    w.on_next_frame(move |w, cx| {
        let n = frames.get();
        let ix = 980 - (n % 1960).abs_diff(980);
        if table
            .update(cx, |t, cx| t.scroll_to_row(ix as usize, cx))
            .is_ok()
        {
            frames.set(n + 1);
            frame(w, table, frames)
        }
    });
}
