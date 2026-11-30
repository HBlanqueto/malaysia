use std::fs::metadata;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::LazyLock;

use smithay::reexports::wayland_server::{Client, DisplayHandle};

pub static INSTALL_DIR: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| Some(std::env::current_exe().ok()?.parent()?.to_path_buf()));

pub fn runs_sibling(client: &Client, display: &DisplayHandle, name: &str) -> bool {
    let file = |path: PathBuf| metadata(path).ok().map(|file| (file.dev(), file.ino()));
    let Some(sibling) = INSTALL_DIR.as_deref().and_then(|dir| file(dir.join(name))) else {
        return false;
    };
    client
        .get_credentials(display)
        .ok()
        .and_then(|credentials| file(format!("/proc/{}/exe", credentials.pid).into()))
        == Some(sibling)
}
