use std::time::Duration;

use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::surface::render_elements_from_surface_tree;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::desktop::{
    LayerMap, LayerSurface, PopupManager, WindowSurfaceType, layer_map_for_output,
};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use smithay::wayland::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, WlrLayerShellHandler,
    WlrLayerShellState,
};
use smithay::wayland::shell::xdg::PopupSurface;

use crate::effects::Effects;
use crate::protocols::{focus, sibling};
use crate::spring::Spring;
use crate::state::{Element, State};
use crate::windows::frame::Window;
use crate::workspaces::expansion::Expansion;
use crate::workspaces::full_screen::{full_screen_window, split_windows};

struct Shell(&'static str);

fn trusted_binary(layer: Layer) -> &'static str {
    match layer {
        Layer::Background => "malaysia-wallpaper",
        Layer::Bottom => "fushi",
        Layer::Top | Layer::Overlay => "malaysia-shell",
    }
}

const OMEGA: f64 = ctdesign::FULLSCREEN_BAR.omega as f64;
const DAMPING: f64 = ctdesign::FULLSCREEN_BAR.damping as f64;

#[derive(Default)]
pub struct BarReveal {
    shown: bool,
    armed_at: Option<Duration>,
    slide: Spring,
    notified: Option<WlSurface>,
    pub over_full_screen: bool,
}

pub fn bar_alpha(expansion: &Expansion) -> f32 {
    (1.0 - expansion.progress.value).clamp(0.0, 1.0) as f32
}

#[derive(Clone, Copy)]
pub struct ShellShown {
    bar: f64,
    dock: f64,
}

fn shown(expansion: &Expansion, shell: ShellShown) -> impl Iterator<Item = (Layer, f32)> {
    let top_alpha = if shell.bar > 0.0 {
        bar_alpha(expansion)
    } else {
        0.0
    };
    [(Layer::Overlay, 1.0), (Layer::Top, top_alpha)]
        .into_iter()
        .filter(|(_, alpha)| *alpha > 0.0)
}

fn is_dock(surface: &LayerSurface) -> bool {
    surface.namespace() == "dock"
}

fn bar_bottom(layers: &LayerMap) -> i32 {
    layers
        .layers_on(Layer::Top)
        .filter(|surface| !is_dock(surface))
        .filter_map(|surface| layers.layer_geometry(surface))
        .map(|geometry| geometry.loc.y + geometry.size.h)
        .max()
        .unwrap_or(0)
}

fn drawn_at(
    surface: &LayerSurface,
    layers: &LayerMap,
    shell: ShellShown,
) -> Option<Point<f64, Logical>> {
    let geometry = layers.layer_geometry(surface)?;
    let hidden = if surface.layer() != Layer::Top {
        0.0
    } else if is_dock(surface) {
        (1.0 - shell.dock) * f64::from(geometry.size.h)
    } else {
        (shell.bar - 1.0) * f64::from(bar_bottom(layers))
    };
    Some(geometry.loc.to_f64() + Point::from((0.0, hidden)))
}

fn desktop_layers<'a>(
    layers: &'a LayerMap,
    expansion: &Expansion,
    shell: ShellShown,
) -> impl Iterator<Item = (&'a LayerSurface, Point<i32, Logical>)> {
    let shown = shell.dock > 0.0 && bar_alpha(expansion) > 0.0;
    layers
        .layers_on(Layer::Bottom)
        .rev()
        .filter(move |_| shown)
        .filter_map(|surface| Some((surface, layers.layer_geometry(surface)?.loc)))
}

pub fn push_desktop(
    renderer: &mut GlesRenderer,
    layers: &LayerMap,
    expansion: &Expansion,
    shell: ShellShown,
    scale: f64,
    frame: &mut Vec<Element>,
) {
    for (surface, location) in desktop_layers(layers, expansion, shell) {
        frame.extend(render_elements_from_surface_tree::<_, Element>(
            renderer,
            surface.wl_surface(),
            location.to_physical_precise_round(scale),
            scale,
            bar_alpha(expansion),
            Kind::Unspecified,
        ));
    }
}

fn bar_menu_open(layers: &LayerMap) -> bool {
    layers.layers_on(Layer::Top).any(|surface| {
        PopupManager::popups_for_surface(surface.wl_surface())
            .next()
            .is_some()
    })
}

pub fn push_shell(
    renderer: &mut GlesRenderer,
    effects: &Effects,
    layers: &LayerMap,
    expansion: &Expansion,
    shell: ShellShown,
    scale: f64,
    frame: &mut Vec<Element>,
) {
    for (layer, alpha) in shown(expansion, shell) {
        for surface in layers.layers_on(layer).rev() {
            let Some(drawn_at) = drawn_at(surface, layers, shell) else {
                continue;
            };
            let location = drawn_at.to_physical_precise_round(scale);
            effects.push_layer_popups(renderer, surface, location, alpha, scale, frame);
            frame.extend(render_elements_from_surface_tree::<_, Element>(
                renderer,
                surface.wl_surface(),
                location,
                scale,
                alpha,
                Kind::Unspecified,
            ));
            if is_dock(surface) {
                effects.push_dock(surface, location, scale, frame);
            }
        }
    }
    for (surface, location) in desktop_layers(layers, expansion, shell) {
        let location = location.to_physical_precise_round(scale);
        effects.push_layer_popups(
            renderer,
            surface,
            location,
            bar_alpha(expansion),
            scale,
            frame,
        );
    }
}

impl State {
    pub fn shell_under(
        &self,
        location: Point<f64, Logical>,
    ) -> Option<(LayerSurface, WlSurface, Point<f64, Logical>)> {
        let output = self.output_geometry()?.loc.to_f64();
        let layers = layer_map_for_output(&self.output);
        let shell = self.shell_shown();
        shown(&self.expansion, shell)
            .flat_map(|(layer, _)| layers.layers_on(layer).rev())
            .find_map(|surface| {
                let origin = output + drawn_at(surface, &layers, shell)?;
                let (hit, at) = surface.surface_under(location - origin, WindowSurfaceType::ALL)?;
                Some((surface.clone(), hit, at.to_f64() + origin))
            })
    }

    pub fn desktop_under(
        &self,
        location: Point<f64, Logical>,
        kind: WindowSurfaceType,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let output = self.output_geometry()?.loc.to_f64();
        let layers = layer_map_for_output(&self.output);
        desktop_layers(&layers, &self.expansion, self.shell_shown()).find_map(
            |(surface, location_on_output)| {
                let origin = output + location_on_output.to_f64();
                let (hit, at) = surface.surface_under(location - origin, kind)?;
                Some((hit, at.to_f64() + origin))
            },
        )
    }

    pub fn shell_shown(&self) -> ShellShown {
        let is_desktop = |index: usize| {
            f64::from(u8::from(
                full_screen_window(&self.desktops[index]).is_none(),
            ))
        };
        let desktop_share = self.slide.as_ref().map_or_else(
            || is_desktop(self.current_desktop),
            |slide| {
                let position = slide
                    .position
                    .value
                    .clamp(0.0, (self.desktops.len() - 1) as f64);
                let fraction = position.fract();
                is_desktop(position.floor() as usize) * (1.0 - fraction)
                    + is_desktop(position.ceil() as usize) * fraction
            },
        );
        ShellShown {
            bar: desktop_share.max(self.bar_reveal.slide.value),
            dock: desktop_share,
        }
    }

    fn full_screen_surface(&self) -> Option<WlSurface> {
        full_screen_window(&self.desktops[self.current_desktop])
            .filter(|_| !self.expansion.open)
            .map(|window| window.toplevel().unwrap().wl_surface().clone())
    }

    pub fn track_bar(&mut self, location: Point<f64, Logical>) {
        let Some(output) = self.output_geometry() else {
            return;
        };
        if self.full_screen_surface().is_none() {
            return;
        }
        let y = location.y - f64::from(output.loc.y);
        let bar = ctdesign::FULLSCREEN_BAR;
        if self.bar_reveal.shown {
            let layers = layer_map_for_output(&self.output);
            let hide_line = f64::from(bar_bottom(&layers)) + f64::from(bar.hide_below);
            let hidden = y > hide_line && !bar_menu_open(&layers);
            drop(layers);
            if hidden {
                self.hide_bar();
            }
        } else if y > f64::from(bar.reveal_edge) {
            self.bar_reveal.armed_at = None;
        } else if self.bar_reveal.armed_at.is_none() {
            self.arm_bar();
        }
    }

    fn drop_title_bars(&mut self) {
        let Some(output) = self.output_geometry() else {
            return;
        };
        let desktop = &self.desktops[self.current_desktop];
        let windows: [Option<Window>; 2] = match split_windows(desktop) {
            Some((left, right)) => [Some(left.clone()), Some(right.clone())],
            None => [full_screen_window(desktop).cloned(), None],
        };
        let progress = self.bar_reveal.slide.value.clamp(0.0, 1.0);
        let revealed = self.bar_reveal.shown || progress > 0.0;
        let bottom = bar_bottom(&layer_map_for_output(&self.output));
        for window in windows.into_iter().flatten() {
            window.reveal_bar(true);
            let bar = window.bar();
            window.reveal_bar(revealed && bar > 0);
            if bar == 0 {
                continue;
            }
            let shown = if revealed {
                (progress * f64::from(bottom + bar)).round() as i32 - bar
            } else {
                0
            };
            let desktop = &mut self.desktops[self.current_desktop];
            if let Some(location) = desktop.element_location(&window)
                && location.y != output.loc.y + shown
            {
                desktop.relocate_element(&window, (location.x, output.loc.y + shown));
                self.needs_redraw = true;
            }
        }
    }

    fn arm_bar(&mut self) {
        let now = self.start_time.elapsed();
        self.bar_reveal.armed_at = Some(now);
        let delay = Duration::from_millis(u64::from(ctdesign::FULLSCREEN_BAR.reveal_delay_ms));
        if let Err(error) =
            self.loop_handle
                .insert_source(Timer::from_duration(delay), move |_, _, state| {
                    if state.bar_reveal.armed_at == Some(now) {
                        state.reveal_bar();
                    }
                    TimeoutAction::Drop
                })
        {
            tracing::error!(%error, "bar timer failed");
        }
    }

    fn reveal_bar(&mut self) {
        let Some(surface) = self.full_screen_surface() else {
            return;
        };
        let bottom = bar_bottom(&layer_map_for_output(&self.output));
        focus::send_bar(&surface, true, bottom.max(0) as u32);
        self.bar_reveal.notified = Some(surface);
        self.bar_reveal.armed_at = None;
        self.slide_bar(true);
    }

    fn hide_bar(&mut self) {
        if let Some(surface) = self.bar_reveal.notified.take() {
            focus::send_bar(&surface, false, 0);
        }
        self.bar_reveal.armed_at = None;
        self.slide_bar(false);
    }

    fn slide_bar(&mut self, shown: bool) {
        let now = self.start_time.elapsed();
        let reveal = &mut self.bar_reveal;
        let target = f64::from(u8::from(reveal.shown));
        let (value, velocity) = reveal.slide.at(OMEGA, DAMPING, target, now);
        reveal.shown = shown;
        reveal.slide = Spring::new(value, velocity, now);
        self.needs_redraw = true;
    }

    pub fn advance_bar(&mut self, now: Duration) {
        let current = self.full_screen_surface();
        if current.is_none() {
            self.bar_reveal.armed_at = None;
        }
        if current.is_some() != self.bar_reveal.over_full_screen {
            self.bar_reveal.over_full_screen = current.is_some();
            self.send_shell_bar();
        }
        if (self.bar_reveal.shown || self.bar_reveal.notified.is_some())
            && current != self.bar_reveal.notified
        {
            self.hide_bar();
        }
        let scale = self.output.current_scale().fractional_scale();
        let stride = f64::from(bar_bottom(&layer_map_for_output(&self.output))) * scale;
        let target = f64::from(u8::from(self.bar_reveal.shown));
        self.needs_redraw |= self
            .bar_reveal
            .slide
            .advance(OMEGA, DAMPING, target, now, stride)
            == Some(true);
        self.drop_title_bars();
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

    pub fn desktop_layer(&self) -> Option<WlSurface> {
        layer_map_for_output(&self.output)
            .layers_on(Layer::Bottom)
            .filter(|_| self.is_desktop(self.current_desktop))
            .find(|layer| layer.can_receive_keyboard_focus())
            .map(|layer| layer.wl_surface().clone())
    }

    pub fn is_desktop_layer(&self, surface: &WlSurface) -> bool {
        self.shell_layer(surface)
            .is_some_and(|layer| layer.layer() == Layer::Bottom)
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
        let owner = layer
            .user_data()
            .get::<Shell>()
            .map_or(trusted_binary(Layer::Background), |shell| shell.0);
        if owner != trusted_binary(layer.layer()) {
            layers.unmap_layer(&layer);
            layer.layer_surface().send_close();
            return;
        }
        layers.arrange();
        layer.layer_surface().send_pending_configure();
        drop(layers);
        self.keep_below_menu_bar();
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
        let binary = trusted_binary(layer);
        let client = surface.wl_surface().client();
        let trusted = client
            .is_some_and(|client| sibling::runs_sibling(&client, &self.display_handle, binary));
        if !trusted {
            surface.send_close();
            return;
        }
        let surface = LayerSurface::new(surface, namespace);
        if layer != Layer::Background {
            surface.user_data().insert_if_missing(|| Shell(binary));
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
