//! The notices of what Tabflip is made with (`scripts/licenses.R` gathers
//! them), carried in the app and shown from About.

static NOTICES: &[u8] = include_bytes!("../assets/licenses.txt");

/// Written down where nothing of the person's is, and opened: whether it was.
pub fn show() -> bool {
    let dir = tabflip_core::config::home().join("cache");
    let path = dir.join("licenses.txt");
    let _ = std::fs::create_dir_all(&dir);
    (std::fs::read(&path).ok().as_deref() == Some(NOTICES) || std::fs::write(&path, NOTICES).is_ok()) && crate::sys::open_path(&path)
}
