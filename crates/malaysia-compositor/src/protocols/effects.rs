use limitless::server::effects::limitless_effects_v1::limitless_effects_v1::{
    self, LimitlessEffectsV1,
};
use limitless::server::effects::limitless_effects_v1::limitless_glass_effect_v1::{
    self, LimitlessGlassEffectV1,
};
use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::{
    self, LimitlessVisualEffectV1, Material,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, Resource, Weak};
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::compositor::{Cacheable, SurfaceData, with_states};
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::state::State;

pub const VERSION: u32 = 1;
pub const MAX_RECTS: usize = 16;

pub type Rects = [Rectangle<i32, Logical>; MAX_RECTS];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Material(Material),
    Glass,
}

#[derive(Clone, Copy, Default)]
pub struct EffectState {
    pub kind: Option<Kind>,
    pub radius: u32,
    pub rects: Rects,
    pub commit: CommitCounter,
}

impl Cacheable for EffectState {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        *self
    }

    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        if (self.kind, self.radius, self.rects) != (into.kind, into.radius, into.rects) {
            *into = EffectState {
                commit: into.commit,
                ..self
            };
            into.commit.increment();
        }
    }
}

pub fn committed(states: &SurfaceData) -> EffectState {
    *states.cached_state.get::<EffectState>().current()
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

struct EffectSurface(Weak<WlSurface>);

impl EffectSurface {
    fn edit(&self, edit: impl FnOnce(&mut EffectState)) {
        if let Ok(surface) = self.0.upgrade() {
            with_states(&surface, |states| {
                edit(states.cached_state.get::<EffectState>().pending());
            });
        }
    }
}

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
                data_init.init(id, EffectSurface(surface.downgrade()));
            }
            limitless_effects_v1::Request::CreateGlassEffect { id, surface } => {
                data_init.init(id, EffectSurface(surface.downgrade()));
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

impl Dispatch2<LimitlessVisualEffectV1, State> for EffectSurface {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &LimitlessVisualEffectV1,
        request: limitless_visual_effect_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        self.edit(|pending| match request {
            limitless_visual_effect_v1::Request::SetMaterial { material } => {
                pending.kind = material.into_result().ok().map(Kind::Material);
            }
            limitless_visual_effect_v1::Request::SetShape { radius, rects } => {
                pending.radius = radius;
                pending.rects = parsed(&rects);
            }
            limitless_visual_effect_v1::Request::Destroy => {
                *pending = EffectState::default();
            }
            _ => {}
        });
    }
}

impl Dispatch2<LimitlessGlassEffectV1, State> for EffectSurface {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &LimitlessGlassEffectV1,
        request: limitless_glass_effect_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        self.edit(|pending| match request {
            limitless_glass_effect_v1::Request::SetStyle { .. } => {
                pending.kind = Some(Kind::Glass);
            }
            limitless_glass_effect_v1::Request::SetShape { radius, rects } => {
                pending.radius = radius;
                pending.rects = parsed(&rects);
            }
            limitless_glass_effect_v1::Request::Destroy => {
                *pending = EffectState::default();
            }
            _ => {}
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
