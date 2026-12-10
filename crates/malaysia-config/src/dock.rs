use serde::Deserialize;

use crate::load;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(default, rename_all = "kebab-case")]
pub struct Dock {
    pub persistent_apps: Vec<String>,
}

impl Default for Dock {
    fn default() -> Dock {
        Dock {
            persistent_apps: ["org.malaysia.Fushi", "malaysia-expansion", "foot"]
                .map(str::to_owned)
                .into(),
        }
    }
}

impl Dock {
    pub fn load() -> Dock {
        load("dock")
    }
}
