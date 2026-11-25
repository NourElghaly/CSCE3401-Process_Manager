// paths.rs
//
// Where LPM keeps its files, following the XDG Base Directory spec
// (T-043, architecture §2 "paths"). (Person B)
//
//   rules file   $XDG_CONFIG_HOME/lpm/rules.conf  (default ~/.config/lpm/rules.conf)
//   audit log    $XDG_STATE_HOME/lpm/audit.log    (default ~/.local/state/lpm/audit.log)
//   engine lock  $XDG_RUNTIME_DIR/lpm/engine.lock (a local, per-user folder that
//                is emptied at logout; falls back to the state folder with a warning)
//
// The spec says a relative path in these variables must be ignored.

use std::env;

// The folder for LPM's state (the audit log): $XDG_STATE_HOME/lpm.
pub fn state_dir() -> String {
    format!(
        "{}/lpm",
        xdg_dir(String::from("XDG_STATE_HOME"), String::from(".local/state"))
    )
}

// The folder for LPM's settings (the rules file): $XDG_CONFIG_HOME/lpm.
pub fn config_dir() -> String {
    format!(
        "{}/lpm",
        xdg_dir(String::from("XDG_CONFIG_HOME"), String::from(".config"))
    )
}

// The full path of the audit log (FR-12, K-019).
pub fn audit_log_path() -> String {
    format!("{}/audit.log", state_dir())
}

// The full path of the default rules file (FR-15).
pub fn rules_file_path() -> String {
    format!("{}/rules.conf", config_dir())
}

// The rule-engine lock file and whether it had to fall back to the state
// folder (so the caller can warn: the state folder may be on NFS, where the
// lock would be shared between machines, flock(2) NOTES, SEC-09).
pub fn engine_lock_path() -> (String, bool) {
    match env::var("XDG_RUNTIME_DIR") {
        Ok(value) if value.starts_with('/') => (format!("{}/lpm/engine.lock", value), false),
        _ => (format!("{}/engine.lock", state_dir()), true),
    }
}

// The value of an XDG variable if it is an absolute path, otherwise
// $HOME/<default_below_home>. If HOME is missing too, the current folder.
fn xdg_dir(variable: String, default_below_home: String) -> String {
    if let Ok(value) = env::var(&variable) {
        if value.starts_with('/') {
            return value;
        }
    }
    match env::var("HOME") {
        Ok(home) => format!("{}/{}", home, default_below_home),
        Err(_) => String::from("."),
    }
}

// The parent folder of a file path ("/a/b/c.log" -> "/a/b").
pub fn parent_folder(path: String) -> String {
    match path.rfind('/') {
        Some(0) => String::from("/"),
        Some(position) => path[..position].to_string(),
        None => String::from("."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_folder_of_paths() {
        assert_eq!(
            parent_folder(String::from("/home/a/.local/state/lpm/audit.log")),
            "/home/a/.local/state/lpm"
        );
        assert_eq!(parent_folder(String::from("/audit.log")), "/");
        assert_eq!(parent_folder(String::from("audit.log")), ".");
    }
}
