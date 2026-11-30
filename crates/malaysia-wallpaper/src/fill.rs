pub fn uv_window(image: (u32, u32), surface: (u32, u32)) -> [f32; 4] {
    let width_ratio = surface.0 as f32 / image.0 as f32;
    let height_ratio = surface.1 as f32 / image.1 as f32;
    let scale = width_ratio.max(height_ratio);
    let width = width_ratio / scale;
    let height = height_ratio / scale;
    [(1.0 - width) / 2.0, (1.0 - height) / 2.0, width, height]
}

#[cfg(test)]
mod tests {
    use super::uv_window;

    #[test]
    fn a_square_image_on_a_wide_screen_loses_its_top_and_bottom_quarters() {
        assert_eq!(uv_window((100, 100), (200, 100)), [0.0, 0.25, 1.0, 0.5]);
    }

    #[test]
    fn a_square_image_on_a_tall_screen_loses_its_side_quarters() {
        assert_eq!(uv_window((100, 100), (100, 200)), [0.25, 0.0, 0.5, 1.0]);
    }

    #[test]
    fn an_image_of_the_screen_shape_is_shown_whole_at_any_size() {
        assert_eq!(uv_window((3840, 2160), (1920, 1080)), [0.0, 0.0, 1.0, 1.0]);
    }
}
