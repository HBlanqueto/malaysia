use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::surface::render_elements_from_surface_tree;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::desktop::{LayerMap, LayerSurface, WindowSurfaceType, layer_map_for_output};
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use smithay::wayland::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, WlrLayerShellHandler,
    WlrLayerShellState,
};
use smithay::wayland::shell::xdg::PopupSurface;

use crate::effects::Effects;
use crate::protocols::sibling;
use crate::state::{Element, State};
use crate::workspaces::expansion::Expansion;

struct Shell;

pub fn bar_alpha(expansion: &Expansion) -> f32 {
    (1.0 - expansion.progress.value).clamp(0.0, 1.0) as f32
}

fn shown(expansion: &Expansion) -> impl Iterator<Item = (Layer, f32)> {
    [(Layer::Overlay, 1.0), (Layer::Top, bar_alpha(expansion))]
        .into_iter()
        .filter(|(_, alpha)| *alpha > 0.0)
}

pub fn push_shell(
    renderer: &mut GlesRenderer,
    effects: &Effects,
    layers: &LayerMap,
    expansion: &Expansion,
    scale: f64,
    frame: &mut Vec<Element>,
) {
    for (layer, alpha) in shown(expansion) {
        for surface in layers.layers_on(layer).rev() {
            let Some(geometry) = layers.layer_geometry(surface) else {
                continue;
            };
            let location = geometry.loc.to_physical_precise_round(scale);
            effects.push_layer_popups(renderer, surface, location, alpha, scale, frame);
            frame.extend(render_elements_from_surface_tree::<_, Element>(
                renderer,
                surface.wl_surface(),
                location,
                scale,
                alpha,
                Kind::Unspecified,
            ));
        }
    }
}

impl State {
    pub fn shell_under(
        &self,
        location: Point<f64, Logical>,
    ) -> Option<(LayerSurface, WlSurface, Point<f64, Logical>)> {
        let output = self.output_geometry()?.loc;
        let layers = layer_map_for_output(&self.output);
        let point = location - output.to_f64();
        shown(&self.expansion).find_map(|(layer, _)| {
            let surface = layers.layer_under(layer, point)?;
            let origin = layers.layer_geometry(surface)?.loc;
            let (hit, at) =
                surface.surface_under(point - origin.to_f64(), WindowSurfaceType::ALL)?;
            Some((surface.clone(), hit, (at + origin + output).to_f64()))
        })
    }

    pub fn shell_layer(&self, surface: &WlSurface) -> Option<LayerSurface> {
        layer_map_for_output(&self.output)
            .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
            .filter(|layer| layer.user_data().get::<Shell>().is_some())
            .cloned()
    }

    pub fn exclusive_layer(&self) -> Option<WlSurface> {
        let layers = layer_map_for_output(&self.output);
        [Layer::Overlay, Layer::Top]
            .into_iter()
            .flat_map(|layer| layers.layers_on(layer).rev())
            .find(|layer| {
                layer.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive
            })
            .map(|layer| layer.wl_surface().clone())
    }

    pub fn commit_layer(&mut self, root: &WlSurface) {
        let mut layers = layer_map_for_output(&self.output);
        let Some(layer) = layers
            .layer_for_surface(root, WindowSurfaceType::TOPLEVEL)
            .cloned()
        else {
            return;
        };
        let wallpaper = layer.layer() == Layer::Background;
        if layer.layer() == Layer::Bottom || wallpaper == layer.user_data().get::<Shell>().is_some()
        {
            layers.unmap_layer(&layer);
            layer.layer_surface().send_close();
            return;
        }
        layers.arrange();
        layer.layer_surface().send_pending_configure();
        drop(layers);
        self.wallpaper_changed |= wallpaper;
        let keyboard = self.seat.get_keyboard().unwrap();
        if let Some(exclusive) = self.exclusive_layer()
            && !keyboard.is_grabbed()
            && keyboard.current_focus() != Some(exclusive.clone())
        {
            keyboard.set_focus(self, Some(exclusive), SERIAL_COUNTER.next_serial());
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
        let binary = match layer {
            Layer::Background => Some("malaysia-wallpaper"),
            Layer::Top | Layer::Overlay => Some("malaysia-shell"),
            Layer::Bottom => None,
        };
        let client = surface.wl_surface().client();
        let trusted = binary.zip(client).is_some_and(|(name, client)| {
            sibling::runs_sibling(&client, &self.display_handle, name)
        });
        if !trusted {
            surface.send_close();
            return;
        }
        let surface = LayerSurface::new(surface, namespace);
        if layer != Layer::Background {
            surface.user_data().insert_if_missing(|| Shell);
        }
        if let Err(error) = layer_map_for_output(&self.output).map_layer(&surface) {
            tracing::warn!(%error, "layer map failed");
        }
    }

    fn new_popup(&mut self, _parent: WlrLayerSurface, popup: PopupSurface) {
        self.unconstrain_popup(&popup);
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        self.needs_redraw = true;
        let mut layers = layer_map_for_output(&self.output);
        let layer = layers
            .layer_for_surface(surface.wl_surface(), WindowSurfaceType::TOPLEVEL)
            .cloned();
        if let Some(layer) = &layer {
            layers.unmap_layer(layer);
        }
        drop(layers);
        if layer.is_none_or(|layer| layer.user_data().get::<Shell>().is_none()) {
            self.wallpaper_sample = None;
        }
        let keyboard = self.seat.get_keyboard().unwrap();
        if keyboard.current_focus().as_ref() == Some(surface.wl_surface()) {
            self.focus_top_window(SERIAL_COUNTER.next_serial());
        }
    }
}
