use smithay::desktop::{LayerMap, LayerSurface, WindowSurfaceType, layer_map_for_output};
use smithay::reexports::wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface};
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::shell::wlr_layer::{
    Layer, LayerSurface as WlrLayerSurface, WlrLayerShellHandler, WlrLayerShellState,
};

use crate::state::State;

pub fn wallpapers(
    layers: &LayerMap,
) -> impl Iterator<Item = (&WlSurface, Rectangle<i32, Logical>)> {
    layers
        .layers_on(Layer::Background)
        .rev()
        .filter_map(|layer| Some((layer.wl_surface(), layers.layer_geometry(layer)?)))
}

impl State {
    pub fn commit_wallpaper(&self, root: &WlSurface) {
        let mut layers = layer_map_for_output(&self.output);
        if let Some(layer) = layers
            .layer_for_surface(root, WindowSurfaceType::TOPLEVEL)
            .cloned()
        {
            layers.arrange();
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
        if layer != Layer::Background {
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
        let mut layers = layer_map_for_output(&self.output);
        if let Some(layer) = layers
            .layer_for_surface(surface.wl_surface(), WindowSurfaceType::TOPLEVEL)
            .cloned()
        {
            layers.unmap_layer(&layer);
        }
    }
}
