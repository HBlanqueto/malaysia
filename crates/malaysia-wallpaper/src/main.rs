mod fill;
mod gpu;

use std::error::Error;
use std::path::Path;
use std::time::Duration;

use ferricast_player::{Clock, Due, Player};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use sctk::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use sctk::dispatch2::Dispatch2;
use sctk::output::{OutputHandler, OutputInfo, OutputState};
use sctk::reexports::calloop::EventLoop;
use sctk::reexports::calloop_wayland_source::WaylandSource;
use sctk::reexports::client::globals::registry_queue_init;
use sctk::reexports::client::protocol::wl_output::{Transform, WlOutput};
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, Proxy, QueueHandle};
use sctk::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use sctk::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use sctk::registry::{ProvidesRegistryState, RegistryState};
use sctk::shell::WaylandSurface;
use sctk::shell::wlr_layer::{
    Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use sctk::{delegate_dispatch2, delegate_registry, registry_handlers};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::prelude::*;

use crate::gpu::{Gpu, Picture};

const LATE_FRAME_LIMIT: Duration = Duration::from_millis(50);

struct Wallpaper {
    target: wgpu::Surface<'static>,
    layer: LayerSurface,
    viewport: WpViewport,
    output: WlOutput,
    size: (u32, u32),
    pixels: Option<(u32, u32)>,
    destination: (u32, u32),
    buffer: (u32, u32),
    awaiting_frame: bool,
}

impl Wallpaper {
    fn configured(&self) -> bool {
        self.size.0 > 0 && self.size.1 > 0
    }

    fn buffer_size(&self) -> (u32, u32) {
        self.pixels.unwrap_or(self.size)
    }

    fn stale(&self) -> bool {
        (self.destination, self.buffer) != (self.size, self.buffer_size())
    }

    fn draw(&mut self, gpu: &mut Gpu, qh: &QueueHandle<App>) {
        if !self.configured() || self.awaiting_frame {
            return;
        }
        if self.destination != self.size {
            self.viewport
                .set_destination(self.size.0 as i32, self.size.1 as i32);
            self.destination = self.size;
        }
        let buffer = self.buffer_size();
        if buffer != self.buffer {
            gpu.configure(&self.target, buffer);
            self.buffer = buffer;
        }
        let surface = self.layer.wl_surface();
        let request_frame = || {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        };
        self.awaiting_frame = gpu.draw(&self.target, buffer, request_frame) || {
            gpu.configure(&self.target, buffer);
            gpu.draw(&self.target, buffer, request_frame)
        };
        if !self.awaiting_frame {
            self.size = (0, 0);
        }
    }
}

struct Video {
    player: Player,
    clock: Clock,
}

struct App {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    viewporter: WpViewporter,
    gpu: Gpu,
    video: Option<Video>,
    wallpapers: Vec<Wallpaper>,
}

impl App {
    fn playing(&self) -> bool {
        self.video.is_some()
            && self
                .wallpapers
                .iter()
                .any(|wallpaper| wallpaper.configured() && !wallpaper.awaiting_frame)
    }

    fn next_frame(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(video) = &mut self.video else {
            return Ok(());
        };
        let mut rewound = false;
        loop {
            match video
                .player
                .next_frame()
                .and_then(|frame| frame.map(|frame| frame.into_cpu()).transpose())
            {
                Ok(Some(frame)) => {
                    if video.clock.wait_for(frame.timestamp_us) != Due::Late {
                        self.gpu.show(&frame);
                        return Ok(());
                    }
                    continue;
                }
                Err(error) if !rewound => tracing::warn!(%error, "the video starts again"),
                Ok(None) if !rewound => {}
                result => {
                    result?;
                    return Err("the video has no frame after a rewind".into());
                }
            }
            video.player.rewind()?;
            video.clock = Clock::new(LATE_FRAME_LIMIT);
            rewound = true;
        }
    }

    fn draw_ready(&mut self, qh: &QueueHandle<App>) {
        for wallpaper in &mut self.wallpapers {
            wallpaper.draw(&mut self.gpu, qh);
        }
    }
}

fn mode_pixels(info: &OutputInfo) -> Option<(u32, u32)> {
    let mode = info.modes.iter().find(|mode| mode.current)?;
    Some((mode.dimensions.0 as u32, mode.dimensions.1 as u32))
}

fn wallpaper_of<'a>(
    wallpapers: &'a mut [Wallpaper],
    surface: &WlSurface,
) -> Option<&'a mut Wallpaper> {
    wallpapers
        .iter_mut()
        .find(|wallpaper| wallpaper.layer.wl_surface() == surface)
}

fn open(path: &Path) -> Result<(Gpu, Option<Video>), Box<dyn Error>> {
    let still = path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("heic") || extension.eq_ignore_ascii_case("heif")
    });
    if still {
        let context = HeifContext::read_from_file(&path.to_string_lossy())?;
        let image = LibHeif::new().decode(
            &context.primary_image_handle()?,
            ColorSpace::Rgb(RgbChroma::Rgba),
            None,
        )?;
        let plane = image.planes().interleaved.ok_or("no RGBA plane")?;
        return Ok((Gpu::new(Picture::Still(plane))?, None));
    }
    let mut player = Player::open(path)?;
    let first = player.next_frame()?.ok_or("the video has no frame")?;
    let color = player.video().color;
    let (frame, video) = match player.next_frame()? {
        Some(second) => {
            let clock = Clock::new(LATE_FRAME_LIMIT);
            (second, Some(Video { player, clock }))
        }
        None => (first, None),
    };
    let gpu = Gpu::new(Picture::Video {
        frame: &frame.into_cpu()?,
        color,
    })?;
    Ok((gpu, video))
}

fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .finish()
        .with("info,ferricast=warn".parse::<Targets>()?)
        .init();
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: malaysia-wallpaper <image.heic | video>")?;
    let (gpu, video) = open(Path::new(&path))?;
    let connection = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init(&connection)?;
    let qh = queue.handle();
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh)?,
        layer_shell: LayerShell::bind(&globals, &qh)?,
        viewporter: globals.bind(&qh, 1..=1, NoEvents)?,
        gpu,
        video,
        wallpapers: Vec::new(),
    };
    let mut event_loop = EventLoop::try_new()?;
    WaylandSource::new(connection, queue)
        .insert(event_loop.handle())
        .map_err(|error| error.error)?;
    loop {
        event_loop.dispatch(app.playing().then_some(Duration::ZERO), &mut app)?;
        if app.playing() {
            app.next_frame()?;
            event_loop.dispatch(Duration::ZERO, &mut app)?;
            app.draw_ready(&qh);
        }
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, connection: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        let layer = self.layer_shell.create_layer_surface(
            qh,
            self.compositor.create_surface(qh),
            Layer::Background,
            Some("malaysia-wallpaper"),
            Some(&output),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.commit();
        let target = match self.gpu.surface(connection, layer.wl_surface()) {
            Ok(target) => target,
            Err(error) => {
                tracing::error!(%error, "no Vulkan surface");
                return;
            }
        };
        let viewport = self
            .viewporter
            .get_viewport(layer.wl_surface(), qh, NoEvents);
        let pixels = self.outputs.info(&output).as_ref().and_then(mode_pixels);
        self.wallpapers.push(Wallpaper {
            target,
            layer,
            viewport,
            output,
            size: (0, 0),
            pixels,
            destination: (0, 0),
            buffer: (0, 0),
            awaiting_frame: false,
        });
    }

    fn update_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        let pixels = self.outputs.info(&output).as_ref().and_then(mode_pixels);
        let Some(wallpaper) = self
            .wallpapers
            .iter_mut()
            .find(|wallpaper| wallpaper.output == output)
        else {
            return;
        };
        wallpaper.pixels = pixels;
        if wallpaper.stale() {
            wallpaper.draw(&mut self.gpu, qh);
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.wallpapers
            .retain(|wallpaper| wallpaper.output != output);
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.wallpapers
            .retain(|wallpaper| wallpaper.layer.wl_surface() != layer.wl_surface());
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let Some(wallpaper) = wallpaper_of(&mut self.wallpapers, layer.wl_surface()) else {
            return;
        };
        wallpaper.size = configure.new_size;
        wallpaper.draw(&mut self.gpu, qh);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        let Some(wallpaper) = wallpaper_of(&mut self.wallpapers, surface) else {
            return;
        };
        wallpaper.awaiting_frame = false;
        if wallpaper.stale() {
            wallpaper.draw(&mut self.gpu, qh);
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers![OutputState];
}

struct NoEvents;

impl<I: Proxy> Dispatch2<I, App> for NoEvents {
    fn event(&self, _: &mut App, _: &I, _: I::Event, _: &Connection, _: &QueueHandle<App>) {}
}

delegate_registry!(App);
delegate_dispatch2!(App);
