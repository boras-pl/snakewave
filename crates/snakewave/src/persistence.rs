//! Persistence for the best score.
//!
//! `snakewave` owns all file I/O — `game_core` stays headless. The best score
//! lives in a per-user config directory:
//! - Windows: `%APPDATA%\snakewave\best.json` (falling back to
//!   `%USERPROFILE%\AppData\Roaming\snakewave\best.json`)
//! - other platforms: `~/.config/snakewave/best.json` (`$HOME`-based)
//!
//! (a plain JSON file)
//!
//! - **Reads are tolerant**: a missing or unreadable/invalid file yields `0`.
//! - **Writes are atomic**: write to a sibling temp file, then rename over the
//!   target (same filesystem, so the rename is atomic).
//! - **Never panics**: write/read failures are returned/logged by the caller;
//!   the game keeps running with an in-memory best either way.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// Which platform's config rules to apply. Tests drive both through
/// [`config_dir`] without needing to spawn real processes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Platform {
    Windows,
    Other,
}

/// An env var that exists but is empty is treated as unset.
fn non_empty(value: Option<OsString>) -> Option<OsString> {
    value.filter(|v| !v.is_empty())
}

/// Config directory for `platform`, derived from the given environment
/// access. Returns `None` when the required env var(s) are missing — the
/// game then runs without persistence rather than failing or panicking.
fn config_dir(
    platform: Platform,
    env: &mut impl FnMut(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    match platform {
        Platform::Windows => {
            if let Some(appdata) = non_empty(env("APPDATA")) {
                return Some(PathBuf::from(appdata).join("snakewave"));
            }
            let userprofile = non_empty(env("USERPROFILE"))?;
            Some(
                PathBuf::from(userprofile)
                    .join("AppData")
                    .join("Roaming")
                    .join("snakewave"),
            )
        }
        Platform::Other => {
            let home = non_empty(env("HOME"))?;
            Some(PathBuf::from(home).join(".config").join("snakewave"))
        }
    }
}

/// Platform-appropriate `best.json` path (`<config dir>/best.json`), or `None`
/// if the config directory can't be resolved — the caller skips persistence in
/// that case and the game runs with an in-memory best.
pub fn config_path() -> Option<PathBuf> {
    let platform = if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Other
    };
    config_dir(platform, &mut |name| std::env::var_os(name)).map(|dir| dir.join("best.json"))
}

/// Read the persisted best score. Any failure (missing file, unreadable,
/// invalid contents) → 0. Never panics.
pub fn read_best(path: &Path) -> u32 {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return 0,
    };
    parse_best(&text)
}

/// Tolerant, dependency-free JSON read: scans for the `"best"` key and takes
/// the digits that follow its colon. Returns 0 for anything else.
fn parse_best(text: &str) -> u32 {
    let Some(start) = text.find("\"best\"") else {
        return 0;
    };
    let rest = &text[start + "\"best\"".len()..];
    let Some(colon) = rest.find(':') else {
        return 0;
    };
    let rest = &rest[colon + 1..];
    let mut value = String::new();
    for ch in rest.chars().skip_while(|c| c.is_whitespace()) {
        if !ch.is_ascii_digit() {
            break;
        }
        value.push(ch);
    }
    value.parse().unwrap_or(0)
}

/// Write the best score atomically: temp file in the same directory, then
/// rename over the target. Creates the directory if missing.
pub fn write_best(path: &Path, best: u32) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(".best.json.tmp");
    fs::write(&tmp, format!("{{\"best\": {}}}\n", best))?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unique temp dir per test, removed at the end (best-effort).
    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "snakewave-test-{}-{}-{}",
            std::process::id(),
            tag,
            nanos
        ));
        let _ = fs::remove_dir_all(&dir); // stale leftover from a killed run
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path) {
        let _ = fs::remove_dir_all(dir);
    }

    fn env_of<'a>(vars: &'a [(&'a str, &'a str)]) -> impl FnMut(&str) -> Option<OsString> + 'a {
        move |name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| OsString::from(*v))
        }
    }

    #[test]
    fn windows_prefers_appdata() {
        let mut env = env_of(&[
            ("APPDATA", r"C:\Users\sam\AppData\Roaming"),
            ("USERPROFILE", r"C:\Users\sam"),
        ]);
        let dir = config_dir(Platform::Windows, &mut env).unwrap();
        assert_eq!(
            dir,
            PathBuf::from(r"C:\Users\sam\AppData\Roaming").join("snakewave")
        );
    }

    #[test]
    fn windows_falls_back_to_userprofile_appdata_roaming() {
        let mut env = env_of(&[("USERPROFILE", r"C:\Users\sam")]);
        let dir = config_dir(Platform::Windows, &mut env).unwrap();
        assert_eq!(
            dir,
            PathBuf::from(r"C:\Users\sam")
                .join("AppData")
                .join("Roaming")
                .join("snakewave")
        );
    }

    #[test]
    fn windows_ignores_empty_appdata_and_treats_missing_both_as_none() {
        let mut env = env_of(&[("APPDATA", ""), ("USERPROFILE", r"C:\Users\sam")]);
        let dir = config_dir(Platform::Windows, &mut env).unwrap();
        assert_eq!(
            dir,
            PathBuf::from(r"C:\Users\sam")
                .join("AppData")
                .join("Roaming")
                .join("snakewave")
        );

        let mut env = env_of(&[]);
        assert_eq!(config_dir(Platform::Windows, &mut env), None);
    }

    #[test]
    fn unix_uses_home_config_dir() {
        let mut env = env_of(&[("HOME", "/home/sam")]);
        let dir = config_dir(Platform::Other, &mut env).unwrap();
        assert_eq!(
            dir,
            PathBuf::from("/home/sam").join(".config").join("snakewave")
        );
    }

    #[test]
    fn unix_treats_missing_or_empty_home_as_none() {
        let mut env = env_of(&[]);
        assert_eq!(config_dir(Platform::Other, &mut env), None);

        let mut env = env_of(&[("HOME", "")]);
        assert_eq!(config_dir(Platform::Other, &mut env), None);
    }

    #[test]
    fn write_then_read_roundtrips() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("best.json");
        write_best(&path, 80).unwrap();
        assert_eq!(read_best(&path), 80);
        cleanup(&dir);
    }

    #[test]
    fn missing_file_reads_as_zero() {
        let dir = temp_dir("missing");
        let path = dir.join("best.json");
        assert_eq!(read_best(&path), 0);
        cleanup(&dir);
    }

    #[test]
    fn invalid_contents_read_as_zero() {
        let dir = temp_dir("invalid");
        let path = dir.join("best.json");

        for text in ["", "not json", "{}", "{\"best\": \"NaN\"}"] {
            fs::write(&path, text).unwrap();
            assert_eq!(read_best(&path), 0, "text {text:?} must read as 0");
        }
        cleanup(&dir);
    }

    #[test]
    fn tolerates_whitespace_and_trailing_fields() {
        let dir = temp_dir("tolerant");
        let path = dir.join("best.json");

        fs::write(&path, "{ \"best\" : 42, \"other\" : \"ignored\" }").unwrap();
        assert_eq!(read_best(&path), 42);

        fs::write(&path, "{\"best\":7}").unwrap();
        assert_eq!(read_best(&path), 7);
        cleanup(&dir);
    }

    #[test]
    fn write_creates_missing_directory_and_leaves_no_tmp_file() {
        let dir = temp_dir("creates-dir");
        let path = dir.join("nested").join("best.json");
        write_best(&path, 5).unwrap();
        assert_eq!(read_best(&path), 5);
        // atomic tmp→rename must not leave the temp file behind
        assert!(!dir.join("nested").join(".best.json.tmp").exists());
        cleanup(&dir);
    }
}
