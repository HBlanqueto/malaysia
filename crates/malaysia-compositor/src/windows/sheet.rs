use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::time::Duration;

use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::Material;
use smithay::desktop::Space;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::IsAlive;
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
use smithay::wayland::shell::xdg::dialog::ToplevelDialogHint;

use crate::protocols::effects::{self, EffectState, Kind};
use crate::protocols::window_style::Panel;
use crate::spring::REDUCED_MOTION;
use crate::state::State;
use crate::windows::frame::{Window, shown};

struct Presenting {
    started: Duration,
    drawn: Cell<Option<Presented>>,
}

#[derive(Clone, Copy)]
pub struct Presented {
    pub opacity: f32,
    pub lift: f64,
    pub scale: f64,
}

pub fn progress(elapsed: Duration, milliseconds: u32) -> f32 {
    (elapsed.as_secs_f32() * 1000.0 / milliseconds as f32).min(1.0)
}

pub fn eased(elapsed: Duration, milliseconds: u32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress(elapsed, milliseconds))
}

fn alert_scale(elapsed: Duration) -> f32 {
    let growing = elapsed.saturating_sub(Duration::from_millis(u64::from(
        ctdesign::GLASS_ALERT_SCALE_START_MS,
    )));
    let grown = eased(
        growing,
        ctdesign::GLASS_ALERT_PEAK_MS - ctdesign::GLASS_ALERT_SCALE_START_MS,
        ctdesign::GLASS_ALERT_SCALE_IN_CURVE,
    );
    let settling = elapsed.saturating_sub(Duration::from_millis(u64::from(
        ctdesign::GLASS_ALERT_PEAK_MS,
    )));
    let settled = ctdesign::ease_in_out(progress(
        settling,
        ctdesign::GLASS_ALERT_PRESENT_MS - ctdesign::GLASS_ALERT_PEAK_MS,
    ));
    let peak = ctdesign::GLASS_ALERT_PEAK_SCALE;
    let start = ctdesign::GLASS_ALERT_START_SCALE;
    start + (peak - start) * grown + (1.0 - peak) * settled
}

fn presented(alert: bool, elapsed: Duration) -> Option<Presented> {
    let milliseconds = elapsed.as_millis();
    match alert {
        true => {
            let longest = ctdesign::GLASS_ALERT_FADE_IN_MS.max(ctdesign::GLASS_ALERT_PRESENT_MS);
            (milliseconds < u128::from(longest)).then(|| Presented {
                opacity: eased(
                    elapsed,
                    ctdesign::GLASS_ALERT_FADE_IN_MS,
                    ctdesign::GLASS_ALERT_FADE_IN_CURVE,
                ),
                lift: 0.0,
                scale: f64::from(alert_scale(elapsed)),
            })
        }
        false => {
            let longest = ctdesign::GLASS_SHEET_FADE_IN_MS.max(ctdesign::GLASS_SHEET_SLIDE_IN_MS);
            (milliseconds < u128::from(longest)).then(|| {
                let slid = eased(
                    elapsed,
                    ctdesign::GLASS_SHEET_SLIDE_IN_MS,
                    ctdesign::GLASS_SHEET_SLIDE_IN_CURVE,
                );
                Presented {
                    opacity: progress(elapsed, ctdesign::GLASS_SHEET_FADE_IN_MS),
                    lift: f64::from(ctdesign::GLASS_SHEET_OFFSET * (1.0 - slid)),
                    scale: 1.0,
                }
            })
        }
    }
}

pub fn presenting(window: &Window) -> Option<Presented> {
    window.user_data().get::<Presenting>()?.drawn.get()
}

pub fn settle_presenting(window: &Window) {
    if let Some(presenting) = window.user_data().get::<Presenting>() {
        presenting.drawn.set(None);
    }
}

pub fn panel_effect(window: &Window) -> Option<EffectState> {
    let effect = with_states(window.toplevel().unwrap().wl_surface(), effects::committed);
    (matches!(
        effect.kind,
        Some(Kind::Material(Material::Sheet | Material::Alert))
    ) && effect.rects.contains(&window.geometry()))
    .then_some(effect)
}

pub fn is_alert(window: &Window) -> bool {
    panel_effect(window).is_some_and(|effect| effect.kind == Some(Kind::Material(Material::Alert)))
}

pub fn sheet_parent(window: &Window) -> Option<WlSurface> {
    with_states(window.toplevel().unwrap().wl_surface(), |states| {
        let role = states
            .data_map
            .get::<XdgToplevelSurfaceData>()?
            .lock()
            .unwrap();
        role.parent
            .clone()
            .filter(|_| role.dialog_hint == ToplevelDialogHint::Modal)
    })
}

pub fn main_window(desktop: &Space<Window>) -> Option<&Window> {
    let mut main = desktop
        .elements()
        .rev()
        .find(|window| window.panel().is_none())?;
    while let Some(parent) = sheet_parent(main).and_then(|parent| {
        desktop
            .elements()
            .find(|window| window.toplevel().unwrap().wl_surface() == &parent)
    }) {
        main = parent;
    }
    Some(main)
}

pub fn child_below(desktop: &Space<Window>, parent: &Window) -> Option<Window> {
    let surface = parent.toplevel().unwrap().wl_surface();
    desktop
        .elements()
        .take_while(|window| *window != parent)
        .find(|window| window.toplevel().unwrap().parent().as_ref() == Some(surface))
        .cloned()
}

pub fn floating_below(desktop: &Space<Window>, raised: &Window) -> Option<Window> {
    let client = raised.toplevel().unwrap().client();
    desktop
        .elements()
        .take_while(|window| *window != raised)
        .find(|window| {
            window
                .panel()
                .is_some_and(|flags| flags.contains(Panel::Floating))
                && window.toplevel().unwrap().client() == client
        })
        .cloned()
}

pub fn modal_child(desktop: &Space<Window>, parent: &Window) -> Option<Window> {
    let surface = parent.toplevel().unwrap().wl_surface();
    desktop
        .elements()
        .find(|window| window.alive() && sheet_parent(window).as_ref() == Some(surface))
        .cloned()
}

impl State {
    pub fn modal_motion_held(&self) -> bool {
        REDUCED_MOTION.load(Ordering::Relaxed)
            || self.expansion.progress.value > 0.0
            || self.slide.is_some()
    }

    pub fn advance_panels(&mut self, now: Duration) {
        let held = self.modal_motion_held();
        let mut moving = false;
        for window in self.desktops.iter().flat_map(Space::elements) {
            if sheet_parent(window).is_none() || !shown(window.toplevel().unwrap().wl_surface()) {
                continue;
            }
            let presenting = window.user_data().get_or_insert(|| Presenting {
                started: now,
                drawn: Cell::new(None),
            });
            let drawn = presented(is_alert(window), now.saturating_sub(presenting.started))
                .filter(|_| !held);
            presenting.drawn.set(drawn);
            moving |= drawn.is_some();
        }
        self.needs_redraw |= moving;
    }
}
