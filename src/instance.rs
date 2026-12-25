use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::tray::TrayAction;

const OPEN_COMMAND: &str = "open\n";

/// Returns the per-user Unix socket path used for single-instance enforcement.
pub fn socket_path() -> PathBuf {
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        PathBuf::from(runtime_dir).join("tazk.sock")
    } else {
        std::env::temp_dir().join("tazk.sock")
    }
}

/// Guard that removes the Unix socket file on clean shutdown.
pub struct InstanceGuard {
    path: PathBuf,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Attempts to acquire the single-instance lock.
///
/// - If another Tazk instance is already listening, sends `"open"` to bring its
///   window to the front and returns `None` so this process should exit cleanly.
/// - Otherwise binds the socket (clearing stale files after crashes), spawns a
///   background listener thread forwarding `TrayAction::Open` to `action_tx`,
///   and returns `Some(InstanceGuard)`.
pub fn acquire_or_notify(action_tx: async_channel::Sender<TrayAction>) -> Option<InstanceGuard> {
    let path = socket_path();
    acquire_or_notify_at(&path, action_tx)
}

pub fn acquire_or_notify_at(
    path: &Path,
    action_tx: async_channel::Sender<TrayAction>,
) -> Option<InstanceGuard> {
    if notify_existing(path) {
        return None;
    }

    // Remove any stale socket left behind by an unclean exit.
    let _ = fs::remove_file(path);

    let listener = match UnixListener::bind(path) {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("tazk: single-instance socket unavailable ({err}); continuing");
            return None;
        }
    };

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok() && line.trim() == "open" {
                let _ = action_tx.try_send(TrayAction::Open);
            }
        }
    });

    Some(InstanceGuard {
        path: path.to_path_buf(),
    })
}

fn notify_existing(path: &Path) -> bool {
    let Ok(mut stream) = UnixStream::connect(path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    stream.write_all(OPEN_COMMAND.as_bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_sock(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("tazk-test-{label}-{nanos}.sock"))
    }

    #[test]
    fn second_instance_notifies_first_and_returns_none() {
        let sock = unique_sock("ipc");
        let (tx, rx) = async_channel::unbounded();

        let guard = acquire_or_notify_at(&sock, tx.clone()).expect("first instance binds");
        let second = acquire_or_notify_at(&sock, tx);
        assert!(second.is_none(), "second instance must not acquire lock");

        let received = rx
            .recv_blocking()
            .expect("first instance receives open action");
        assert_eq!(received, TrayAction::Open);

        drop(guard);
        assert!(!sock.exists(), "socket removed on drop");
    }
}
