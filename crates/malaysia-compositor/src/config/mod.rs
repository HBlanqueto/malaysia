use std::os::fd::AsFd;
use std::sync::atomic::Ordering;

use malaysia_config::{Change, Keyboard, Watch};
use smithay::reexports::calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic};

use crate::spring::REDUCED_MOTION;
use crate::state::{Backend, State};

pub fn watch(loop_handle: &LoopHandle<'static, State>) -> Result<(), Box<dyn std::error::Error>> {
    let mut watch = Watch::new()?;
    let fd = watch.as_fd().try_clone_to_owned()?;
    loop_handle.insert_source(
        Generic::new(fd, Interest::READ, Mode::Level),
        move |_, _, state| match watch.drain() {
            Ok(events) => {
                if events.iter().any(Change::restyles) {
                    state.restyle();
                }
                if events
                    .iter()
                    .any(|event| matches!(event, Change::Defaults(_)))
                {
                    state.set_key_repeat();
                }
                Ok(PostAction::Continue)
            }
            Err(error) => {
                tracing::warn!(%error, "the settings are no longer followed");
                Ok(PostAction::Remove)
            }
        },
    )?;
    Ok(())
}

impl State {
    fn set_key_repeat(&self) {
        let keyboard = Keyboard::load();
        self.seat
            .get_keyboard()
            .unwrap()
            .change_repeat_info(keyboard.repeat_rate.into(), keyboard.repeat_delay.into());
    }

    pub fn restyle(&mut self) {
        let appearance = malaysia_config::appearance();
        REDUCED_MOTION.store(appearance.reduced_motion, Ordering::Relaxed);
        let effects = match &mut self.backend {
            Backend::Drm(drm) => &mut drm.effects,
            Backend::Winit(winit) => &mut winit.effects,
        };
        effects.restyle(&appearance);
        self.needs_redraw = true;
    }
}
