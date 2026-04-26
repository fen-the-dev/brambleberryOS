use std::cell::RefCell;
use std::ffi::OsString;
use std::rc::Rc;
use std::time::{Duration, Instant};

use smithay::backend::input::{InputBackend, InputEvent};
use smithay::backend::renderer::gles2::{Gles2Error, Gles2Renderer, Gles2Texture};
use smithay::backend::renderer::{Frame, ImportShm, Transform};
use smithay::backend::winit;
use smithay::reexports::wayland_server::Display;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_callback::WlCallback;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::compositor::{
    BufferAssignment, SurfaceAttributes, compositor_init, with_states,
};
use smithay::wayland::shell::xdg::{XdgRequest, xdg_shell_init};
use smithay::wayland::shm::init_shm_global;

#[cfg(target_os = "linux")]
use smithay::backend::allocator::dmabuf::Dmabuf;
#[cfg(target_os = "linux")]
use smithay::backend::drm::{DrmDevice, DrmEvent, GbmBufferedSurface};
#[cfg(target_os = "linux")]
use smithay::backend::egl::{EGLContext, EGLDisplay};
#[cfg(target_os = "linux")]
use smithay::backend::renderer::{Bind, Renderer};
#[cfg(target_os = "linux")]
use smithay::backend::session::{Session, Signal as SessionSignal, auto::AutoSession};
#[cfg(target_os = "linux")]
use smithay::reexports::calloop::EventLoop;
#[cfg(target_os = "linux")]
use smithay::reexports::drm::control::{
    Device as ControlDevice, connector::State as ConnectorState,
};
#[cfg(target_os = "linux")]
use smithay::reexports::gbm::Device as GbmDevice;
#[cfg(target_os = "linux")]
use smithay::reexports::nix::fcntl::OFlag;
#[cfg(target_os = "linux")]
use smithay::utils::signaling::{Linkable, Signaler};
#[cfg(target_os = "linux")]
use smithay::wayland::output::{Mode as OutputMode, Output, PhysicalProperties};
#[cfg(target_os = "linux")]
use smithay::reexports::wayland_server::protocol::wl_output::Subpixel as WlSubpixel;
#[cfg(target_os = "linux")]
use std::os::unix::io::{AsRawFd, IntoRawFd, RawFd};
#[cfg(target_os = "linux")]
use std::path::PathBuf;

struct Window {
    surface: WlSurface,
    pending_buffer: Option<WlBuffer>,
    texture: Option<Gles2Texture>,
    callbacks: Vec<WlCallback>,
}

impl Window {
    fn new(surface: WlSurface) -> Self {
        Self {
            surface,
            pending_buffer: None,
            texture: None,
            callbacks: Vec::new(),
        }
    }
}

struct State {
    windows: Vec<Window>,
    start_time: Instant,
    needs_redraw: bool,
}

impl State {
    fn new() -> Self {
        Self {
            windows: Vec::new(),
            start_time: Instant::now(),
            needs_redraw: true,
        }
    }

    fn window_for(&mut self, surface: &WlSurface) -> &mut Window {
        if let Some(idx) = self
            .windows
            .iter()
            .position(|w| w.surface.as_ref().equals(surface.as_ref()))
        {
            &mut self.windows[idx]
        } else {
            self.windows.push(Window::new(surface.clone()));
            self.windows.last_mut().unwrap()
        }
    }

    fn drop_dead(&mut self) {
        self.windows.retain(|w| w.surface.as_ref().is_alive());
    }
}

fn handle_commit(surface: &WlSurface, state: &Rc<RefCell<State>>) {
    let mut state = state.borrow_mut();
    state.needs_redraw = true;
    let window = state.window_for(surface);

    let mut new_buffer: Option<WlBuffer> = None;
    let mut new_callbacks: Vec<WlCallback> = Vec::new();

    let _ = with_states(surface, |states| {
        let mut attrs = states.cached_state.current::<SurfaceAttributes>();
        match attrs.buffer.take() {
            Some(BufferAssignment::NewBuffer { buffer, .. }) => {
                new_buffer = Some(buffer);
            }
            Some(BufferAssignment::Removed) => {
                // client detached; drop pending and texture below
                new_buffer = None;
            }
            None => {}
        }
        new_callbacks.append(&mut attrs.frame_callbacks);
    });

    if let Some(buffer) = new_buffer {
        if let Some(old) = window.pending_buffer.replace(buffer) {
            // client committed faster than we drew; release the stale one
            old.release();
        }
    }
    window.callbacks.extend(new_callbacks);
}

fn handle_xdg_request(request: XdgRequest) {
    match request {
        XdgRequest::NewToplevel { surface } => {
            // Initial configure with size 0,0 lets the client pick its own size.
            // send_configure handles the serial; smithay tracks pending state.
            surface.send_configure();
        }
        XdgRequest::NewPopup { surface } => {
            surface.send_configure();
        }
        // ack_configure, ping/pong, and pending-state bookkeeping are all
        // handled inside smithay; we don't need to do anything here for
        // weston-terminal to come up.
        _ => {}
    }
}

fn init_wayland() -> (Display, OsString, Rc<RefCell<State>>) {
    let mut display = Display::new();
    let socket_name = display
        .add_socket_auto()
        .expect("Failed to create Wayland socket");
    let state = Rc::new(RefCell::new(State::new()));
    {
        let state = state.clone();
        compositor_init(
            &mut display,
            move |surface, _dispatch| handle_commit(&surface, &state),
            None,
        );
    }

    init_shm_global(&mut display, vec![], None);

    xdg_shell_init(
        &mut display,
        move |request, _dispatch| handle_xdg_request(request),
        None,
    );

    (display, socket_name, state)
}

fn render_windows<F>(
    renderer: &mut Gles2Renderer,
    frame: &mut F,
    state: &Rc<RefCell<State>>,
) -> Result<(), Gles2Error>
where
    F: Frame<Error = Gles2Error, TextureId = Gles2Texture>,
{
    frame.clear([0.2, 0.4, 0.8, 1.0])?;

    let mut state = state.borrow_mut();
    state.drop_dead();
    let now_ms = state.start_time.elapsed().as_millis() as u32;

    for window in &mut state.windows {
        if let Some(buffer) = window.pending_buffer.take() {
            match renderer.import_shm_buffer(&buffer, None, &[]) {
                Ok(texture) => window.texture = Some(texture),
                Err(e) => eprintln!("import_shm_buffer failed: {:?}", e),
            }
            // Buffer contents are now in a GL texture; client may reuse the buffer.
            buffer.release();
        }

        if let Some(texture) = window.texture.as_ref() {
            if let Err(err) = frame.render_texture_at(
                texture,
                (0.0_f64, 0.0_f64).into(),
                1,
                1.0,
                Transform::Normal,
                1.0,
            ) {
                eprintln!("render_texture_at failed: {:?}", err);
            }
        }

        for cb in window.callbacks.drain(..) {
            cb.done(now_ms);
        }
    }

    Ok(())
}

fn run_winit_backend(display: &mut Display, state: &Rc<RefCell<State>>) {
    let (mut backend, mut input) = winit::init(None).expect("Failed to init winit backend");
    let mut should_render = true;
    backend.window().request_redraw();

    loop {
        if let Err(err) = input.dispatch_new_events(|event| {
            if matches!(
                event,
                InputEvent::Special(winit::WinitEvent::Refresh)
                    | InputEvent::Special(winit::WinitEvent::Resized { .. })
            ) {
                should_render = true;
            }
        }) {
            eprintln!("winit input dispatch failed: {:?}", err);
        }

        if state.borrow().needs_redraw {
            should_render = true;
        }

        if should_render {
            let state_ref = Rc::clone(state);
            if let Err(err) = backend.render(|renderer: &mut Gles2Renderer, frame| {
                if let Err(err) = render_windows(renderer, frame, &state_ref) {
                    eprintln!("winit render failed: {:?}", err);
                }
            }) {
                eprintln!("winit backend render failed: {:?}", err);
            } else {
                should_render = false;
                state.borrow_mut().needs_redraw = false;
            }

            backend.window().request_redraw();
        }

        display.flush_clients(&mut ());
        if let Err(err) = display.dispatch(Duration::from_millis(16), &mut ()) {
            eprintln!("wayland dispatch failed: {:?}", err);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackendKind {
    Winit,
    Drm,
}

impl BackendKind {
    fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "winit" => Some(Self::Winit),
            "drm" => Some(Self::Drm),
            _ => None,
        }
    }

    fn selected() -> Self {
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            if let Some(value) = arg.strip_prefix("--backend=") {
                if let Some(backend) = Self::parse(value) {
                    return backend;
                }
                eprintln!("warning: unrecognized --backend value {:?}, ignoring (valid: winit, drm)", value);
            } else if arg == "--backend" {
                if let Some(value) = args.next() {
                    if let Some(backend) = Self::parse(&value) {
                        return backend;
                    }
                    eprintln!("warning: unrecognized --backend value {:?}, ignoring (valid: winit, drm)", value);
                }
            }
        }

        if let Ok(value) = std::env::var("COMPOSITOR_BACKEND") {
            if let Some(backend) = Self::parse(&value) {
                return backend;
            }
            eprintln!("warning: unrecognized COMPOSITOR_BACKEND value {:?}, ignoring (valid: winit, drm)", value);
        }

        Self::Winit
    }
}

#[derive(Clone)]
#[cfg(target_os = "linux")]
struct SessionFd(RawFd);

#[cfg(target_os = "linux")]
impl AsRawFd for SessionFd {
    fn as_raw_fd(&self) -> RawFd {
        self.0
    }
}

#[cfg(target_os = "linux")]
struct DrmRuntime {
    renderer: Gles2Renderer,
    surface: GbmBufferedSurface<SessionFd>,
    mode_size: (i32, i32),
    frame_pending: bool,
}

#[cfg(target_os = "linux")]
impl DrmRuntime {
    fn on_vblank(&mut self) -> Result<(), String> {
        self.surface
            .frame_submitted()
            .map_err(|e| format!("failed to submit frame: {e:?}"))?;
        self.frame_pending = false;
        Ok(())
    }

    fn render_next(&mut self, state: &Rc<RefCell<State>>) -> Result<bool, String> {
        if self.frame_pending {
            return Ok(false);
        }

        let dmabuf = self
            .surface
            .next_buffer()
            .map_err(|e| format!("failed to acquire drm buffer: {e:?}"))?;
        self.renderer
            .bind(dmabuf)
            .map_err(|e| format!("failed to bind drm target: {e:?}"))?;

        self.renderer
            .render(
                (self.mode_size.0, self.mode_size.1).into(),
                Transform::Normal,
                |renderer, frame| render_windows(renderer, frame, state),
            )
            .map_err(|e| format!("renderer error: {e:?}"))?
            .map_err(|e| format!("frame rendering error: {e:?}"))?;

        self.surface
            .queue_buffer()
            .map_err(|e| format!("failed to queue drm buffer: {e:?}"))?;
        self.frame_pending = true;
        Ok(true)
    }
}

#[cfg(target_os = "linux")]
fn init_drm_runtime(
    session_fd: SessionFd,
    signaler: &Signaler<SessionSignal>,
) -> Result<(DrmDevice<SessionFd>, DrmRuntime), String> {
    let mut drm_device = DrmDevice::new(session_fd.clone(), true, None::<slog::Logger>)
        .map_err(|e| format!("failed to initialize DRM device: {e}"))?;
    drm_device.link(signaler.clone());

    let gbm = GbmDevice::new(session_fd).map_err(|e| format!("failed to initialize GBM: {e}"))?;
    let egl_display = EGLDisplay::new(&gbm, None::<slog::Logger>)
        .map_err(|e| format!("failed to initialize EGL display: {e}"))?;
    let egl_context = EGLContext::new(&egl_display, None::<slog::Logger>)
        .map_err(|e| format!("failed to initialize EGL context: {e}"))?;
    let renderer = unsafe {
        Gles2Renderer::new(egl_context, None::<slog::Logger>)
            .map_err(|e| format!("failed to initialize GLES2 renderer: {e}"))?
    };

    let resources = drm_device
        .resource_handles()
        .map_err(|e| format!("failed to read DRM resources: {e}"))?;
    let connector = resources
        .connectors()
        .iter()
        .filter_map(|handle| drm_device.get_connector(*handle).ok())
        .find(|info| info.state() == ConnectorState::Connected && !info.modes().is_empty())
        .ok_or_else(|| String::from("no connected DRM connector with modes"))?;

    let encoder = connector
        .encoders()
        .iter()
        .filter_map(|enc| *enc)
        .find_map(|enc| drm_device.get_encoder(enc).ok())
        .ok_or_else(|| String::from("no compatible DRM encoder found"))?;

    let possible_crtcs = resources.filter_crtcs(encoder.possible_crtcs());
    let crtc = encoder
        .crtc()
        .or_else(|| possible_crtcs.first().copied())
        .ok_or_else(|| String::from("no compatible CRTC found"))?;

    let mode = connector.modes()[0];
    let (mode_w, mode_h) = mode.size();

    let mut drm_surface = drm_device
        .create_surface(crtc, mode, &[connector.handle()])
        .map_err(|e| format!("failed to create DRM surface: {e}"))?;
    drm_surface.link(signaler.clone());

    let renderer_formats = Bind::<Dmabuf>::supported_formats(&renderer)
        .ok_or_else(|| String::from("renderer has no dmabuf formats"))?;
    let gbm_surface =
        GbmBufferedSurface::new(drm_surface, gbm, renderer_formats, None::<slog::Logger>)
            .map_err(|e| format!("failed to create GBM buffered surface: {e}"))?;

    Ok((
        drm_device,
        DrmRuntime {
            renderer,
            surface: gbm_surface,
            mode_size: (mode_w as i32, mode_h as i32),
            frame_pending: false,
        },
    ))
}

#[cfg(target_os = "linux")]
fn find_first_drm_card() -> Option<PathBuf> {
    let mut cards = std::fs::read_dir("/dev/dri")
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with("card"))
                .unwrap_or(false)
        })
        .collect::<Vec<_>>();
    cards.sort();
    cards.into_iter().next()
}

#[cfg(target_os = "linux")]
fn add_output_global(display: &mut Display, mode_size: (i32, i32)) {
    let (output, _global) = Output::new(
        display,
        "display".into(),
        PhysicalProperties {
            size: (270, 170).into(),
            subpixel: WlSubpixel::Unknown,
            make: "Generic".into(),
            model: "Generic".into(),
        },
        None::<slog::Logger>,
    );
    let mode = OutputMode {
        size: mode_size.into(),
        refresh: 60_000,
    };
    output.set_preferred(mode);
    output.change_current_state(Some(mode), None, None, None);
}

#[cfg(target_os = "linux")]
fn drm_render_loop(
    display: &mut Display,
    state: &Rc<RefCell<State>>,
    mut event_loop: EventLoop<()>,
    runtime: Rc<RefCell<DrmRuntime>>,
) {
    loop {
        event_loop
            .dispatch(Some(Duration::from_millis(16)), &mut ())
            .ok();

        display.flush_clients(&mut ());
        display.dispatch(Duration::from_millis(0), &mut ()).ok();

        let should_render = state.borrow().needs_redraw;
        if should_render {
            match runtime.borrow_mut().render_next(state) {
                Ok(submitted) => {
                    if submitted {
                        state.borrow_mut().needs_redraw = false;
                    }
                }
                Err(err) => eprintln!("drm render failed: {err}"),
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn run_drm_backend(display: &mut Display, state: &Rc<RefCell<State>>) {
    let gpu_path = std::env::var_os("COMPOSITOR_DRM_DEVICE")
        .map(PathBuf::from)
        .or_else(find_first_drm_card)
        .expect("no DRM device found under /dev/dri/card*");

    match AutoSession::new(None::<slog::Logger>) {
        Some((mut session, notifier)) => {
            let signaler = notifier.signaler();
            let flags = OFlag::O_RDWR | OFlag::O_CLOEXEC | OFlag::O_NOCTTY | OFlag::O_NONBLOCK;
            let session_fd = SessionFd(
                session
                    .open(&gpu_path, flags)
                    .expect("failed to open DRM device through session"),
            );

            let (drm_device, runtime) =
                init_drm_runtime(session_fd, &signaler).expect("Failed to initialize DRM backend");
            let runtime = Rc::new(RefCell::new(runtime));

            add_output_global(display, runtime.borrow().mode_size);

            let mut event_loop: EventLoop<()> =
                EventLoop::try_new().expect("Failed to create event loop");
            {
                let runtime = runtime.clone();
                event_loop
                    .handle()
                    .insert_source(drm_device, move |event, _, _| match event {
                        DrmEvent::VBlank(_) => {
                            if let Err(err) = runtime.borrow_mut().on_vblank() {
                                eprintln!("vblank handling failed: {err}");
                            }
                        }
                        DrmEvent::Error(err) => {
                            eprintln!("drm event error: {:?}", err);
                        }
                    })
                    .expect("Failed to register DRM event source");
            }
            event_loop
                .handle()
                .insert_source(notifier, |(), _, _| {})
                .expect("Failed to register session notifier");

            drm_render_loop(display, state, event_loop, runtime);
        }
        None => {
            // No seat session (e.g. running as root over SSH). Open the DRM
            // device directly — no VT switching support, but sufficient for
            // hardware validation.
            eprintln!("No seat session available; opening DRM device directly (requires root).");
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&gpu_path)
                .unwrap_or_else(|e| panic!("failed to open {gpu_path:?} directly: {e}"));
            let session_fd = SessionFd(file.into_raw_fd());
            let signaler = Signaler::new();

            let (drm_device, runtime) =
                init_drm_runtime(session_fd, &signaler).expect("Failed to initialize DRM backend");
            let runtime = Rc::new(RefCell::new(runtime));

            add_output_global(display, runtime.borrow().mode_size);

            let mut event_loop: EventLoop<()> =
                EventLoop::try_new().expect("Failed to create event loop");
            {
                let runtime = runtime.clone();
                event_loop
                    .handle()
                    .insert_source(drm_device, move |event, _, _| match event {
                        DrmEvent::VBlank(_) => {
                            if let Err(err) = runtime.borrow_mut().on_vblank() {
                                eprintln!("vblank handling failed: {err}");
                            }
                        }
                        DrmEvent::Error(err) => {
                            eprintln!("drm event error: {:?}", err);
                        }
                    })
                    .expect("Failed to register DRM event source");
            }
            // No session notifier in direct mode — VT switching is not supported.

            drm_render_loop(display, state, event_loop, runtime);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn run_drm_backend(_display: &mut Display, _state: &Rc<RefCell<State>>) {
    panic!("DRM backend is only supported on Linux targets");
}

fn main() {
    let selected_backend = BackendKind::selected();
    let (mut display, socket_name, state) = init_wayland();

    println!("Wayland socket: {:?}", socket_name);
    println!(
        "Compositor running with backend {:?}. Clients can connect via WAYLAND_DISPLAY={}",
        selected_backend,
        socket_name.to_string_lossy()
    );

    match selected_backend {
        BackendKind::Winit => run_winit_backend(&mut display, &state),
        BackendKind::Drm => run_drm_backend(&mut display, &state),
    }
}
