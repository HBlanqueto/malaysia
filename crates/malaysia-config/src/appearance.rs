use ctappearance::{Resolved, load_appearance, load_dominant, resolve};

pub fn appearance() -> Resolved {
    resolve(&load_appearance(), load_dominant(), false)
}

#[cfg(test)]
mod tests {
    use ctappearance::{AppearanceConfig, ColorScheme};

    use super::*;

    #[test]
    fn by_default_the_desktop_has_the_solid_colours_measured_on_macos_with_reduced_transparency() {
        let measured = [
            (ColorScheme::Light, [0xff; 3], [0xff; 3], [0xda; 4]),
            (ColorScheme::Dark, [0x1e; 3], [0x26; 3], [0x20; 4]),
        ];
        for (color_scheme, window, title_bar, menu_bar) in measured {
            let config = AppearanceConfig {
                color_scheme,
                ..AppearanceConfig::default()
            };
            let look = resolve(&config, None, false);
            assert_eq!(look.surfaces.window.to_rgba8()[..3], window);
            assert_eq!(look.surfaces.toolbar.to_rgba8()[..3], title_bar);
            assert_eq!(look.shell.bar.to_rgba8()[..3], menu_bar[..3]);
            assert!(look.wallpaper_tinting.is_none() && look.reduce_transparency);
        }
    }
}
