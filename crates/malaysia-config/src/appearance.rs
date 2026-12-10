use ctappearance::{Resolved, load_appearance, load_dominant, resolve};

pub fn appearance() -> Resolved {
    resolve(&load_appearance(), load_dominant(), false)
}

#[cfg(test)]
mod tests {
    use ctappearance::{AppearanceConfig, ColorScheme};

    use super::*;

    #[test]
    fn by_default_windows_and_bars_have_the_solid_colours_measured_on_macos_without_tinting() {
        let measured = [
            (ColorScheme::Light, [0xff; 3], [0xff; 3]),
            (ColorScheme::Dark, [0x1e; 3], [0x26; 3]),
        ];
        for (color_scheme, window, bar) in measured {
            let config = AppearanceConfig {
                color_scheme,
                ..AppearanceConfig::default()
            };
            let look = resolve(&config, None, false);
            assert_eq!(look.surfaces.window.to_rgba8()[..3], window);
            assert_eq!(look.surfaces.toolbar.to_rgba8()[..3], bar);
            assert!(look.wallpaper_tinting.is_none() && !look.reduce_transparency);
        }
    }
}
