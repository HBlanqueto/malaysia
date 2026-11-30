mod fill;
mod gpu;

use std::error::Error;
use std::path::Path;
use std::time::Duration;

use ferricast_player::{Clock, Due, Player};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use sctk::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use sctk::output::{OutputHandler, OutputState};
use sctk::reexports::calloop::EventLoop;
use sctk::reexports::calloop_wayland_source::WaylandSource;
use sctk::reexports::client::globals::registry_queue_init;
use sctk::reexports::client::protocol::wl_output::{Transform, WlOutput};
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, QueueHandle};
use sctk::registry::{ProvidesRegistryState, RegistryState};
use sctk::shell::WaylandSurface;
use sctk::shell::wlr_layer::{
    Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use sctk::{delegate_dispatch2, delegate_registry, registry_handlers};

use crate::gpu::{Gpu, Picture};

const LATE_FRAME_LIMIT: Duration = Duration::from_millis(50);

struct Wallpaper {
    target: wgpu::Surface<'static>,
    layer: LayerSurface,
    output: WlOutput,
    size: (u32, u32),
    scale: i32,
    buffer: (u32, u32),
    awaiting_frame: bool,
}

impl Wallpaper {
    fn configured(&self) -> bool {
        self.size.0 > 0 && self.size.1 > 0
    }

    fn buffer_size(&self) -> (u32, u32) {
        let scale = self.scale as u32;
        (self.size.0 * scale, self.size.1 * scale)
    }

    fn draw(&mut self, gpu: &mut Gpu, qh: &QueueHandle<App>) {
        if !self.configured() || self.awaiting_frame {
            return;
        }
        let buffer = self.buffer_size();
        if buffer != self.buffer {
            gpu.configure(&self.target, buffer);
            self.buffer = buffer;
        }
        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(self.scale);
        surface.frame(qh, FrameCallbackData(surface.clone()));
        self.awaiting_frame = gpu.draw(&self.target, buffer) || {
            gpu.configure(&self.target, buffer);
            gpu.draw(&self.target, buffer)
        };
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
        loop {
            let Some(frame) = video.player.next_frame()? else {
                video.player.rewind()?;
                video.clock = Clock::new(LATE_FRAME_LIMIT);
                continue;
            };
            let frame = frame.into_cpu()?;
            if video.clock.wait_for(frame.timestamp_us) != Due::Late {
                self.gpu.show(&frame);
                return Ok(());
            }
        }
    }

    fn draw_ready(&mut self, qh: &QueueHandle<App>) {
        for wallpaper in &mut self.wallpapers {
            wallpaper.draw(&mut self.gpu, qh);
        }
    }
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
        let gpu = Gpu::new(Picture::Still {
            width: plane.width,
            height: plane.height,
            stride: plane.stride,
            pixels: plane.data,
        })?;
        return Ok((gpu, None));
    }
    let mut player = Player::open(path)?;
    let frame = player.next_frame()?.ok_or("the video has no frame")?;
    let gpu = Gpu::new(Picture::Video {
        frame: &frame.into_cpu()?,
        color: player.video().color,
    })?;
    let clock = Clock::new(LATE_FRAME_LIMIT);
    Ok((gpu, Some(Video { player, clock })))
}

fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt().init();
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
        let scale = self
            .outputs
            .info(&output)
            .map_or(1, |info| info.scale_factor);
        self.wallpapers.push(Wallpaper {
            target,
            layer,
            output,
            size: (0, 0),
            scale,
            buffer: (0, 0),
            awaiting_frame: false,
        });
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}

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
        qh: &QueueHandle<Self>,
        surface: &WlSurface,
        scale: i32,
    ) {
        let Some(wallpaper) = wallpaper_of(&mut self.wallpapers, surface) else {
            return;
        };
        wallpaper.scale = scale;
        wallpaper.draw(&mut self.gpu, qh);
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
        if wallpaper.buffer != wallpaper.buffer_size() {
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

delegate_registry!(App);
delegate_dispatch2!(App);
