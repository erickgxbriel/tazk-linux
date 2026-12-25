use std::fs;
use std::path::PathBuf;

/// Returns `~/.config/autostart/tazk.desktop` (respecting `XDG_CONFIG_HOME`).
pub fn autostart_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        let dir = PathBuf::from(xdg);
        if dir.is_absolute() {
            return Some(dir.join("autostart").join("tazk.desktop"));
        }
    }
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("autostart")
            .join("tazk.desktop")
    })
}

/// Builds the XDG autostart `.desktop` entry contents for the given executable path.
pub fn desktop_entry_contents(exec_path: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Tazk\n\
         GenericName=Task, Notes, Focus & Habit Tracker\n\
         Exec={exec_path}\n\
         Icon=tazk\n\
         Terminal=false\n\
         Categories=Office;Utility;\n\
         StartupNotify=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

pub fn is_enabled() -> bool {
    autostart_path().is_some_and(|p| p.exists())
}

pub fn set_enabled(enabled: bool) -> std::io::Result<()> {
    let Some(path) = autostart_path() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Unable to resolve XDG autostart directory",
        ));
    };
    if enabled {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let exec = std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(quote_exec))
            .unwrap_or_else(|| "tazk".to_string());
        fs::write(path, desktop_entry_contents(&exec))
    } else if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn quote_exec(path: &str) -> String {
    if path.contains(' ') {
        format!("\"{}\"", path.replace('"', "\\\""))
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_contains_required_xdg_fields() {
        let content = desktop_entry_contents("/home/user/.local/bin/tazk");
        assert!(content.contains("[Desktop Entry]"));
        assert!(content.contains("Type=Application"));
        assert!(content.contains("Exec=/home/user/.local/bin/tazk"));
        assert!(content.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn quotes_exec_path_with_spaces() {
        assert_eq!(quote_exec("/opt/My Apps/tazk"), "\"/opt/My Apps/tazk\"");
        assert_eq!(quote_exec("/usr/bin/tazk"), "/usr/bin/tazk");
    }
}
