mod appearance;
mod dock;
mod keyboard;

pub use appearance::appearance;
pub use ctappearance::watch::{AppearanceEvent as Change, AppearanceWatch as Watch};
pub use dock::Dock;
pub use keyboard::Keyboard;

use std::io::ErrorKind;

use serde::de::DeserializeOwned;

fn load<T: Default + DeserializeOwned>(domain: &str) -> T {
    let path = ctappearance::config_dir().join(format!("{domain}.domain"));
    match std::fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).unwrap_or_else(|error| {
            tracing::warn!(path = %path.display(), %error, "invalid settings; using the defaults");
            T::default()
        }),
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                tracing::warn!(path = %path.display(), %error, "settings not read; using the defaults");
            }
            T::default()
        }
    }
}
