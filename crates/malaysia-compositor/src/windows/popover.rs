use std::cell::RefCell;
use std::f64::consts::TAU;
use std::time::Duration;

use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::Material;
use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::desktop::{PopupKind, PopupManager, Space};
use smithay::utils::{Logical, Point, Rectangle};
use smithay::wayland::compositor::with_states;

use crate::protocols::effects::{self, Kind};
use crate::protocols::window_style::arrow_tip;
use crate::spring::Spring;
use crate::state::State;

const OMEGA: f64 = TAU * 1000.0 / ctdesign::GLASS_POPOVER_APPEAR_MS as f64;
const DAMPING: f64 = 1.0 - ctdesign::GLASS_POPOVER_APPEAR_BOUNCE as f64;

struct Appearance(RefCell<Spring>);

pub fn appearing(
    popup: &PopupKind,
    offset: Point<i32, Logical>,
) -> Option<(f64, Point<i32, Logical>)> {
    let PopupKind::Xdg(xdg) = popup else {
        return None;
    };
    let factor = with_states(popup.wl_surface(), |states| {
        let spring = states.data_map.get::<Appearance>()?.0.borrow();
        spring.moving().then_some(spring.value)
    })?;
    let anchor = arrow_tip(xdg).or_else(|| {
        xdg.with_committed_state(|state| {
            state.map(|state| {
                (state.positioner.get_anchor_point() - state.geometry.loc)
                    .constrain(Rectangle::from_size(state.geometry.size))
            })
        })
    })?;
    Some((factor, offset + anchor))
}

impl State {
    pub fn advance_popovers(&mut self, now: Duration) {
        if !self.popovers_unsettled {
            return;
        }
        let mut moving = false;
        let scale = self.output.current_scale().fractional_scale();
        for window in self.desktops.iter().flat_map(Space::elements) {
            let root = window.toplevel().unwrap().wl_surface();
            for (popup, _) in PopupManager::popups_for_surface(root) {
                let surface = popup.wl_surface();
                let shown = with_renderer_surface_state(surface, |state| state.buffer().is_some())
                    .unwrap_or(false);
                let size = popup.geometry().size;
                let stride = f64::from(size.w.max(size.h)) * scale;
                moving |= shown
                    && with_states(surface, |states| {
                        effects::committed(states).kind == Some(Kind::Material(Material::Popover))
                            && states
                                .data_map
                                .get_or_insert(|| {
                                    Appearance(RefCell::new(Spring::new(0.0, 0.0, now)))
                                })
                                .0
                                .borrow_mut()
                                .advance(OMEGA, DAMPING, 1.0, now, stride)
                                == Some(true)
                    });
            }
        }
        self.popovers_unsettled = moving;
        self.needs_redraw |= moving;
    }
}
