//! The application keeps the endpoint until the scheduler has shut down.
use crate::Feed;
use sha2::{Digest, Sha256};
use std::{io, path::Path, sync::Arc, time::Duration};
use tokio::{
    net::windows::named_pipe::{ClientOptions, ServerOptions},
    runtime::{Builder, Runtime},
    sync::Notify,
    time::timeout,
};

pub struct Instance {
    _runtime: Runtime,
    activation: Arc<Notify>,
}

impl Instance {
    /// None means that another process received the activation request.
    pub fn acquire(directory: Option<&Path>) -> io::Result<Option<Self>> {
        let key = directory
            .unwrap_or_else(|| Path::new("Rainfall"))
            .as_os_str()
            .as_encoded_bytes();
        let name = format!(r"\\.\pipe\Rainfall-{:02x?}", &Sha256::digest(key)[..]);
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_io()
            .enable_time()
            .build()?;
        let _entered = runtime.enter();
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(true)
            .reject_remote_clients(true);
        let pipe = loop {
            match options.create(&name) {
                Ok(server) => break server,
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    match ClientOptions::new().open(&name) {
                        Ok(client) => {
                            // Keep the client alive until the owner disconnects, even during startup.
                            runtime.block_on(async {
                                let _ = timeout(Duration::from_secs(2), client.readable()).await;
                            });
                            return Ok(None);
                        }
                        // ERROR_PIPE_BUSY: a concurrent launch is already requesting Show.
                        Err(e) if e.raw_os_error() == Some(231) => return Ok(None),
                        Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(e),
                    }
                }
                Err(e) => return Err(e),
            }
        };
        drop(_entered);
        let activation = Arc::new(Notify::new());
        let show = activation.clone();
        runtime.spawn(async move {
            loop {
                match pipe.connect().await {
                    Ok(()) => show.notify_one(),
                    // ERROR_NO_DATA: a client exited before ConnectNamedPipe.
                    Err(e) if e.raw_os_error() == Some(232) => show.notify_one(),
                    Err(e) => {
                        tracing::warn!(name:"pipe_failed",target:"app.instance",os_code=e.raw_os_error());
                        break;
                    }
                }
                if let Err(e) = pipe.disconnect()
                    && e.raw_os_error() != Some(233)
                {
                    tracing::warn!(name:"pipe_failed",target:"app.instance",os_code=e.raw_os_error());
                    break;
                }
            }
        });
        Ok(Some(Self {
            _runtime: runtime,
            activation,
        }))
    }

    pub fn attach(&self, mut feed: Feed) -> Feed {
        feed.activation = self.activation.clone();
        feed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_launches_signal_owner_and_release_on_exit() {
        let path = std::env::temp_dir().join(format!("rainfall-instance-{}", std::process::id()));
        let acquire = || Instance::acquire(Some(&path)).unwrap();
        let first = acquire().unwrap();
        for _ in 0..4 {
            assert!(acquire().is_none());
            first._runtime.block_on(async {
                timeout(Duration::from_secs(2), first.activation.notified())
                    .await
                    .unwrap();
            });
        }
        drop(first);
        assert!(acquire().is_some());
    }
}
