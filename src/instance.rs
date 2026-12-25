use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::tray::TrayAction;

/// Supported command-line invocations forwarded to the running Tazk instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Open,
    NewTask,
    AddTask(String),
}

pub fn parse_cli_args(args: &[String]) -> CliCommand {
    match args {
        [flag] if flag == "--new-task" => CliCommand::NewTask,
        [flag, rest @ ..] if flag == "--add" => {
            let title = rest.join(" ").trim().to_string();
            if title.is_empty() {
                CliCommand::Open
            } else {
                CliCommand::AddTask(title)
            }
        }
        _ => CliCommand::Open,
    }
}

pub fn encode_command(command: &CliCommand) -> String {
    match command {
        CliCommand::Open => "open\n".to_string(),
        CliCommand::NewTask => "new-task\n".to_string(),
        CliCommand::AddTask(title) => {
            let clean = title.replace(['\r', '\n'], " ");
            format!("add {clean}\n")
        }
    }
}

pub fn decode_command(line: &str) -> Option<TrayAction> {
    let trimmed = line.trim();
    if trimmed == "open" {
        Some(TrayAction::Open)
    } else if trimmed == "new-task" {
        Some(TrayAction::NewTask)
    } else if let Some(rest) = trimmed.strip_prefix("add ") {
        let title = rest.trim();
        (!title.is_empty()).then(|| TrayAction::AddTask(title.to_string()))
    } else {
        None
    }
}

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
/// - If another Tazk instance is already listening, sends `command` over the
///   Unix socket and returns `None` so this process exits cleanly.
/// - Otherwise binds the socket (clearing stale files after crashes), spawns a
///   background listener thread forwarding decoded `TrayAction`s to `action_tx`,
///   and returns `Some(InstanceGuard)`.
pub fn acquire_or_notify(
    action_tx: async_channel::Sender<TrayAction>,
    command: &CliCommand,
) -> Option<InstanceGuard> {
    let path = socket_path();
    acquire_or_notify_at(&path, action_tx, command)
}

pub fn acquire_or_notify_at(
    path: &Path,
    action_tx: async_channel::Sender<TrayAction>,
    command: &CliCommand,
) -> Option<InstanceGuard> {
    if notify_existing(path, command) {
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
            if reader.read_line(&mut line).is_ok() {
                if let Some(action) = decode_command(&line) {
                    let _ = action_tx.try_send(action);
                }
            }
        }
    });

    Some(InstanceGuard {
        path: path.to_path_buf(),
    })
}

fn notify_existing(path: &Path, command: &CliCommand) -> bool {
    let Ok(mut stream) = UnixStream::connect(path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    let payload = encode_command(command);
    stream.write_all(payload.as_bytes()).is_ok()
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
    fn parses_cli_commands_and_roundtrips_protocol() {
        assert_eq!(parse_cli_args(&[]), CliCommand::Open);
        assert_eq!(parse_cli_args(&["--new-task".into()]), CliCommand::NewTask);
        assert_eq!(
            parse_cli_args(&["--add".into(), "Comprar".into(), "leite".into()]),
            CliCommand::AddTask("Comprar leite".into())
        );
        assert_eq!(
            parse_cli_args(&["--add".into(), "   ".into()]),
            CliCommand::Open
        );

        assert_eq!(
            decode_command(&encode_command(&CliCommand::Open)),
            Some(TrayAction::Open)
        );
        assert_eq!(
            decode_command(&encode_command(&CliCommand::NewTask)),
            Some(TrayAction::NewTask)
        );
        assert_eq!(
            decode_command(&encode_command(&CliCommand::AddTask("Buy\nmilk".into()))),
            Some(TrayAction::AddTask("Buy milk".into()))
        );
    }

    #[test]
    fn second_instance_notifies_first_and_returns_none() {
        let sock = unique_sock("ipc");
        let (tx, rx) = async_channel::unbounded();

        let guard = acquire_or_notify_at(&sock, tx.clone(), &CliCommand::Open)
            .expect("first instance binds");
        let second = acquire_or_notify_at(&sock, tx.clone(), &CliCommand::Open);
        assert!(second.is_none(), "second instance must not acquire lock");
        assert_eq!(rx.recv_blocking().unwrap(), TrayAction::Open);

        let third = acquire_or_notify_at(&sock, tx.clone(), &CliCommand::NewTask);
        assert!(third.is_none());
        assert_eq!(rx.recv_blocking().unwrap(), TrayAction::NewTask);

        let fourth = acquire_or_notify_at(&sock, tx, &CliCommand::AddTask("Estudar Rust".into()));
        assert!(fourth.is_none());
        assert_eq!(
            rx.recv_blocking().unwrap(),
            TrayAction::AddTask("Estudar Rust".into())
        );

        drop(guard);
        assert!(!sock.exists(), "socket removed on drop");
    }
}
