use limitless::server::effects::limitless_effects_v1::limitless_effects_v1::{
    self, LimitlessEffectsV1,
};
use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::{
    self, BlendingMode, LimitlessVisualEffectV1, Material,
};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{
    Client, DataInit, DisplayHandle, New, Resource, WEnum, Weak,
};
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::compositor::{Cacheable, with_states};
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::state::State;

pub const VERSION: u32 = 1;
pub const MAX_RECTS: usize = 4;

pub type Rects = [Rectangle<i32, Logical>; MAX_RECTS];

#[derive(Clone, Copy, Default)]
struct VisualEffectState {
    sidebar: bool,
    within_window: bool,
    rects: Rects,
}

impl Cacheable for VisualEffectState {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        *self
    }

    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        *into = self;
    }
}

pub fn sidebar_rects(surface: &WlSurface) -> Rects {
    let state = with_states(surface, |states| {
        *states.cached_state.get::<VisualEffectState>().current()
    });
    if state.sidebar && !state.within_window {
        state.rects
    } else {
        Rects::default()
    }
}

fn parsed(bytes: &[u8]) -> Rects {
    let mut rects = Rects::default();
    let (words, _) = bytes.as_chunks::<4>();
    let (quads, _) = words.as_chunks::<4>();
    for (rect, quad) in rects.iter_mut().zip(quads) {
        let [x, y, width, height] = quad.map(i32::from_ne_bytes);
        if width > 0 && height > 0 {
            *rect = Rectangle::new((x, y).into(), (width, height).into());
        }
    }
    rects
}

pub struct EffectsManager;

struct VisualEffect(Weak<WlSurface>);

struct Ignored;

impl GlobalDispatch2<LimitlessEffectsV1, State> for EffectsManager {
    fn bind(
        &self,
        _state: &mut State,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<LimitlessEffectsV1>,
        data_init: &mut DataInit<'_, State>,
    ) {
        data_init.init(resource, EffectsManager);
    }
}

impl Dispatch2<LimitlessEffectsV1, State> for EffectsManager {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &LimitlessEffectsV1,
        request: limitless_effects_v1::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, State>,
    ) {
        match request {
            limitless_effects_v1::Request::CreateVisualEffect { id, surface } => {
                data_init.init(id, VisualEffect(surface.downgrade()));
            }
            limitless_effects_v1::Request::CreateGlassEffect { id, .. } => {
                data_init.init(id, Ignored);
            }
            limitless_effects_v1::Request::CreateGlassContainer { id } => {
                data_init.init(id, Ignored);
            }
            limitless_effects_v1::Request::CreateScrollEdgeEffect { id, .. } => {
                data_init.init(id, Ignored);
            }
            _ => {}
        }
    }
}

impl Dispatch2<LimitlessVisualEffectV1, State> for VisualEffect {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &LimitlessVisualEffectV1,
        request: limitless_visual_effect_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        let Ok(surface) = self.0.upgrade() else {
            return;
        };
        with_states(&surface, |states| {
            let mut cached = states.cached_state.get::<VisualEffectState>();
            let pending = cached.pending();
            match request {
                limitless_visual_effect_v1::Request::SetMaterial { material } => {
                    pending.sidebar = material == WEnum::Value(Material::Sidebar);
                }
                limitless_visual_effect_v1::Request::SetBlendingMode { blending } => {
                    pending.within_window = blending == WEnum::Value(BlendingMode::WithinWindow);
                }
                limitless_visual_effect_v1::Request::SetShape { rects, .. } => {
                    pending.rects = parsed(&rects);
                }
                limitless_visual_effect_v1::Request::Destroy => {
                    *pending = VisualEffectState::default();
                }
                _ => {}
            }
        });
    }
}

impl<I: Resource> Dispatch2<I, State> for Ignored {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &I,
        _request: I::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
    }
}
