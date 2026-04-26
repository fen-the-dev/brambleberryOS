use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use smithay::backend::input::InputBackend;
use smithay::backend::renderer::gles2::{Gles2Renderer, Gles2Texture};
use smithay::backend::renderer::{Frame, ImportShm, Transform};
use smithay::backend::winit;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_callback::WlCallback;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Display;
use smithay::wayland::compositor::{compositor_init, with_states, BufferAssignment, SurfaceAttributes};
use smithay::wayland::shell::xdg::{xdg_shell_init, XdgRequest};
use smithay::wayland::shm::init_shm_global;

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
}

impl State {
    fn new() -> Self {
        Self {
            windows: Vec::new(),
            start_time: Instant::now(),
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

fn main() {
    let mut display = Display::new();
    let socket_name = display
        .add_socket_auto()
        .expect("Failed to create Wayland socket");
    println!("Wayland socket: {:?}", socket_name);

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

    let (mut backend, mut input) = winit::init(None).expect("Failed to init winit backend");

    println!(
        "Compositor running. Clients can connect via WAYLAND_DISPLAY={:?}",
        socket_name
    );

    loop {
        input.dispatch_new_events(|_event| {}).ok();

        let state_ref = state.clone();
        backend
            .render(|renderer: &mut Gles2Renderer, frame| {
                frame.clear([0.2, 0.4, 0.8, 1.0]).unwrap();

                let mut state = state_ref.borrow_mut();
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
                        let _ = frame.render_texture_at(
                            texture,
                            (0.0_f64, 0.0_f64).into(),
                            1,
                            1.0,
                            Transform::Normal,
                            1.0,
                        );
                    }

                    for cb in window.callbacks.drain(..) {
                        cb.done(now_ms);
                    }
                }
            })
            .ok();

        display.flush_clients(&mut ());
        display
            .dispatch(Duration::from_millis(16), &mut ())
            .ok();
    }
}
