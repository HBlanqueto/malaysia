use std::time::Duration;

use smithay::backend::renderer::element::{
    RenderElementStates, default_primary_scanout_output_compare,
};
use smithay::desktop::utils::{
    surface_primary_scanout_output, update_surface_primary_scanout_output,
};
use smithay::desktop::{LayerMap, LayerSurface, WindowSurfaceType, layer_map_for_output};
use smithay::output::Output;
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface};
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::shell::wlr_layer::{
    Layer, LayerSurface as WlrLayerSurface, WlrLayerShellHandler, WlrLayerShellState,
};

use crate::protocols::sibling;
use crate::state::State;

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

impl State {
    pub fn commit_wallpaper(&mut self, root: &WlSurface) {
        let mut layers = layer_map_for_output(&self.output);
        if let Some(layer) = layers
            .layer_for_surface(root, WindowSurfaceType::TOPLEVEL)
            .cloned()
        {
            if layer.layer() != Layer::Background {
                layers.unmap_layer(&layer);
                layer.layer_surface().send_close();
                return;
            }
            layers.arrange();
            self.wallpaper_changed = true;
            layer.layer_surface().send_pending_configure();
        }
    }
}

impl WlrLayerShellHandler for State {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        _output: Option<WlOutput>,
        layer: Layer,
        namespace: String,
    ) {
        let wallpaper = surface.wl_surface().client().is_some_and(|client| {
            sibling::runs_sibling(&client, &self.display_handle, "malaysia-wallpaper")
        });
        if layer != Layer::Background || !wallpaper {
            surface.send_close();
            return;
        }
        let layer = LayerSurface::new(surface, namespace);
        if let Err(error) = layer_map_for_output(&self.output).map_layer(&layer) {
            tracing::warn!(%error, "layer map failed");
        }
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        self.needs_redraw = true;
        self.wallpaper_sample = None;
        let mut layers = layer_map_for_output(&self.output);
        if let Some(layer) = layers
            .layer_for_surface(surface.wl_surface(), WindowSurfaceType::TOPLEVEL)
            .cloned()
        {
            layers.unmap_layer(&layer);
        }
    }
}
