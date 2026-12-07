use std::time::Duration;

use smithay::backend::renderer::element::{
    RenderElementStates, default_primary_scanout_output_compare,
};
use smithay::desktop::utils::{
    surface_primary_scanout_output, update_surface_primary_scanout_output,
};
use smithay::desktop::{LayerMap, layer_map_for_output};
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::shell::wlr_layer::Layer;

pub mod tint;

const HIDDEN_FRAME_INTERVAL: Duration = Duration::from_secs(1);

pub fn wallpapers(
    layers: &LayerMap,
) -> impl Iterator<Item = (&WlSurface, Rectangle<i32, Logical>)> {
    layers
        .layers_on(Layer::Background)
        .rev()
        .filter_map(|layer| Some((layer.wl_surface(), layers.layer_geometry(layer)?)))
}

pub fn update_wallpaper_scanout(layers: &LayerMap, output: &Output, states: &RenderElementStates) {
    for layer in layers.layers() {
        layer.with_surfaces(|surface, data| {
            update_surface_primary_scanout_output(
                surface,
                output,
                data,
                None,
                states,
                default_primary_scanout_output_compare,
            );
        });
    }
}

pub fn send_wallpaper_frames(output: &Output, time: Duration) {
    for layer in layer_map_for_output(output).layers() {
        layer.send_frame(
            output,
            time,
            Some(HIDDEN_FRAME_INTERVAL),
            surface_primary_scanout_output,
        );
    }
}
