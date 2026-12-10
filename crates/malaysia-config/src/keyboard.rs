use serde::Deserialize;

use crate::load;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(default, rename_all = "kebab-case")]
pub struct Keyboard {
    pub repeat_delay: u16,
    pub repeat_rate: u16,
}

impl Default for Keyboard {
    fn default() -> Keyboard {
        Keyboard {
            repeat_delay: 200,
            repeat_rate: 25,
        }
    }
}

impl Keyboard {
    pub fn load() -> Keyboard {
        load("keyboard")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_left_out_keeps_its_default() {
        let keyboard: Keyboard = toml::from_str("repeat-rate = 40").unwrap();
        assert_eq!(
            keyboard,
            Keyboard {
                repeat_rate: 40,
                ..Keyboard::default()
            }
        );
    }
}
