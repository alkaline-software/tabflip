//! Settings, kept as JSON in `~/.alkaline/tabflip/config.json`
//! (`TABFLIP_HOME` puts the folder elsewhere, for a probe). Loading never
//! fails: a missing or malformed file, or a field that does not parse,
//! falls back to the default.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::look::{self, Size};
use crate::shortcut::Shortcut;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The switcher's shortcut, as `Shortcut::to_config` writes it.
    pub shortcut: String,
    /// How long the shortcut must be held before the list shows. A quick
    /// press and release goes to the previous window without it.
    pub appear_delay_ms: u64,
    /// The list's size: "small", "medium" or "large".
    pub size: String,
    /// The selected row's color: a preset's name ("orchid") or "#rrggbb".
    pub highlight: String,
    /// Whether the item stands in the menu bar. Without it, Settings are
    /// reached by opening Tabflip again from Finder or Spotlight.
    pub menu_bar_icon: bool,
    /// The item's clicks swapped: the menu on a left click, Settings on
    /// a right one.
    pub menu_bar_swap: bool,
    /// The window's language: "system", or a code the window has
    /// (`i18n::CHOICES`). On a Mac the app's own `AppleLanguages` is the
    /// setting itself, and this follows it.
    pub language: String,
    /// Whether a newer release is looked for once a day.
    pub check_updates: bool,
    /// When a newer release was last looked for, Unix seconds; 0 = never.
    pub last_update_check: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self { shortcut: Shortcut::default().to_config(), appear_delay_ms: 120, size: Size::default().to_config(), highlight: look::DEFAULT_HIGHLIGHT.into(), menu_bar_icon: true, menu_bar_swap: false, language: "system".into(), check_updates: true, last_update_check: 0 }
    }
}

impl Config {
    pub fn load() -> Self {
        std::fs::read(path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    /// Written to a temporary file and moved over the old one, so a crash
    /// never leaves half a file.
    pub fn save(&self) -> std::io::Result<()> {
        let path = path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }

    /// The shortcut, or the default when the text is not one.
    pub fn shortcut(&self) -> Shortcut {
        Shortcut::from_config(&self.shortcut).unwrap_or_default()
    }

    pub fn set_shortcut(&mut self, shortcut: Shortcut) {
        self.shortcut = shortcut.to_config();
    }

    pub fn size(&self) -> Size {
        Size::from_config(&self.size)
    }

    pub fn set_size(&mut self, size: Size) {
        self.size = size.to_config();
    }

    /// The highlight as the config gives it, or the default when it is
    /// neither a preset nor a color.
    pub fn highlight(&self) -> &str {
        if look::is_highlight(&self.highlight) {
            &self.highlight
        } else {
            look::DEFAULT_HIGHLIGHT
        }
    }

    /// A preset's name, or a color, written as `#rrggbb`. Anything else
    /// is refused.
    pub fn set_highlight(&mut self, text: &str) -> bool {
        if let Some(p) = look::preset(text) {
            self.highlight = p.name.to_lowercase();
        } else if let Some(rgb) = look::parse_hex(text) {
            self.highlight = look::to_hex(rgb);
        } else {
            return false;
        }
        true
    }

    /// Kept between 0 and a second, whatever the file says.
    pub fn appear_delay_ms(&self) -> u64 {
        self.appear_delay_ms.min(1000)
    }
}

/// The studio's folder in the home folder, where each of its apps keeps
/// a folder of its own.
pub fn studio() -> PathBuf {
    dirs::home_dir().unwrap_or_else(std::env::temp_dir).join(".alkaline")
}

/// The folder Tabflip keeps its files in. `TABFLIP_HOME` overrides (tests
/// and probes use it). It is `~/.alkaline/tabflip`; the folder from
/// before the move, `~/Library/Application Support/tabflip`, is moved
/// there whole at the first launch with no other copy running
/// (`settle`, `other_copy_running`).
pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("TABFLIP_HOME") {
        return PathBuf::from(dir);
    }
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let old: Vec<PathBuf> = dirs::config_dir().map(|d| d.join("tabflip")).into_iter().collect();
        let new = studio().join("tabflip");
        // Another copy is looked for only when there is a folder to move: `pgrep` took 26 ms, and a Mac that never had the old folder would pay it at every launch until the first setting is written.
        if !new.exists() {
            if let Some(from) = old.iter().find(|p| p.is_dir()) {
                if other_copy_running() {
                    return from.clone();
                }
            }
        }
        settle(&new, &old)
    })
    .clone()
}

/// Whether a copy of Tabflip other than this process runs now: the
/// installed app beside a dev build, or the one a new launch is about to
/// end. It works in the folder from before and opens its files there by
/// name, so the move waits for a launch with none, and this run uses the
/// folder from before too: moved under it, that copy would make an empty
/// folder at the old place and write there. A Mac's `pgrep` leaves out
/// its own ancestors unless asked (`-a`, which on Linux means something
/// else). Off Unix none is known.
fn other_copy_running() -> bool {
    if !cfg!(unix) {
        return false;
    }
    let args: &[&str] = if cfg!(target_os = "macos") { &["-a", "-i", "-x", "Tabflip"] } else { &["-i", "-x", "Tabflip"] };
    let Ok(out) = std::process::Command::new("pgrep").args(args).output() else { return false };
    let own = std::process::id();
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.split_whitespace().next()?.parse::<u32>().ok()).any(|pid| pid != own)
}

/// Where the data is: `new`, moved there from the first of `old` that is
/// a folder when `new` is not there yet. The move is a rename, whole, so
/// the data is never half in each; nothing is copied. A move that fails
/// leaves the data where it was and that folder is used, so nothing goes
/// missing; another copy of the app that moved it first is no failure.
pub fn settle(new: &Path, old: &[PathBuf]) -> PathBuf {
    if new.exists() {
        return new.to_path_buf();
    }
    let Some(from) = old.iter().find(|p| p.is_dir()) else {
        return new.to_path_buf();
    };
    if let Some(parent) = new.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::rename(from, new) {
        Ok(()) => new.to_path_buf(),
        Err(_) if new.exists() => new.to_path_buf(),
        Err(_) => from.clone(),
    }
}

pub fn path() -> PathBuf {
    home().join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_fields_parse_or_fall_back() {
        let c: Config = serde_json::from_str(r##"{"size":"large","highlight":"#F80"}"##).unwrap();
        assert_eq!(c.size(), Size::Large);
        assert_eq!(c.highlight(), "#F80");
        let c: Config = serde_json::from_str(r#"{"size":"enormous","highlight":"chartreuse"}"#).unwrap();
        assert_eq!(c.size(), Size::Small);
        assert_eq!(c.highlight(), look::DEFAULT_HIGHLIGHT);

        let mut c = Config::default();
        assert!(c.set_highlight("Leaf"));
        assert_eq!(c.highlight, "leaf");
        assert!(c.set_highlight("#F80"));
        assert_eq!(c.highlight, "#ff8800");
        assert!(!c.set_highlight("#ff88"));
        assert_eq!(c.highlight, "#ff8800");
    }

    #[test]
    fn missing_fields_take_defaults() {
        let c: Config = serde_json::from_str(r#"{"shortcut":"alt-tab"}"#).unwrap();
        assert_eq!(c.appear_delay_ms, 120);
        assert!(c.menu_bar_icon && c.check_updates && !c.menu_bar_swap);
        assert_eq!(c.language, "system");
        assert_eq!(c.shortcut().to_config(), "alt-tab");
    }

    #[test]
    fn a_bad_shortcut_is_the_default() {
        let c = Config { shortcut: "nonsense".into(), ..Config::default() };
        assert_eq!(c.shortcut(), Shortcut::default());
    }

    /// A folder of its own under the system's temporary one, gone when
    /// the test ends; never the person's home.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("tabflip-settle-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn settle_moves_the_old_folder_whole() {
        let s = Scratch::new("moves");
        let old = s.0.join("Application Support/tabflip");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("config.json"), "{}").unwrap();
        let new = s.0.join(".alkaline/tabflip");
        assert_eq!(settle(&new, &[old.clone()]), new);
        assert_eq!(fs::read_to_string(new.join("config.json")).unwrap(), "{}");
        assert!(!old.exists());
    }

    #[test]
    fn settle_keeps_a_new_folder_and_leaves_the_old_alone() {
        let s = Scratch::new("keeps");
        let (old, new) = (s.0.join("old"), s.0.join("new"));
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("config.json"), "old").unwrap();
        fs::create_dir_all(&new).unwrap();
        assert_eq!(settle(&new, &[old.clone()]), new);
        assert_eq!(fs::read_to_string(old.join("config.json")).unwrap(), "old");
        assert!(!new.join("config.json").exists());
    }

    #[test]
    fn settle_with_neither_is_the_new_folder() {
        let s = Scratch::new("neither");
        let new = s.0.join(".alkaline/tabflip");
        assert_eq!(settle(&new, &[s.0.join("old")]), new);
        assert!(!new.exists());
    }

    #[test]
    fn settle_keeps_the_old_folder_when_it_cannot_move() {
        let s = Scratch::new("stuck");
        let old = s.0.join("old");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("config.json"), "{}").unwrap();
        // The new folder's parent is a file, so nothing can go under it.
        fs::write(s.0.join(".alkaline"), "").unwrap();
        let new = s.0.join(".alkaline/tabflip");
        assert_eq!(settle(&new, &[old.clone()]), old);
        assert!(old.join("config.json").exists());
    }

    #[test]
    fn delay_is_clamped() {
        let c = Config { appear_delay_ms: 60_000, ..Config::default() };
        assert_eq!(c.appear_delay_ms(), 1000);
    }
}
