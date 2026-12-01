//! Persistence for the best score.
//!
//! `snakewave` owns all file I/O — `game_core` stays headless. The best score
//! lives in `~/.config/snakewave/best.json` (JSON).
//!
//! - **Reads are tolerant**: a missing or unreadable/invalid file yields `0`.
//! - **Writes are atomic**: write to a sibling temp file, then rename over the
//!   target (same filesystem, so the rename is atomic).
//! - **Never panics**: write/read failures are returned/logged by the caller;
//!   the game keeps running with an in-memory best either way.

use std::fs;
use std::path::{Path, PathBuf};

/// `~/.config/snakewave/best.json`, or `None` if HOME is unavailable.
pub fn config_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("snakewave")
            .join("best.json"),
    )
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
