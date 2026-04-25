use smithay::backend::renderer::Frame;
use smithay::backend::input::InputBackend;
use smithay::backend::winit;
use smithay::reexports::calloop::EventLoop;
use smithay::reexports::wayland_server::Display;

fn main() {
    // Create the Wayland display and socket
    let mut display = Display::new();
    let socket_name = display.add_socket_auto().expect("Failed to create Wayland socket");
    println!("Wayland socket: {:?}", socket_name);

    // Create the event loop
    let mut event_loop = EventLoop::<()>::try_new().expect("Failed to create event loop");

    // Initialize the winit backend
    let (mut backend, mut input) = winit::init(None).expect("Failed to init winit backend");

    println!("Compositor running. Clients can connect via WAYLAND_DISPLAY={:?}", socket_name);

    loop {
        input.dispatch_new_events(|_event| {}).unwrap();

        backend.render(|_renderer, frame| {
            frame.clear([0.2, 0.4, 0.8, 1.0]).unwrap();
        }).unwrap();

        // Flush events to clients
        display.flush_clients(&mut ());


        event_loop
            .dispatch(Some(std::time::Duration::from_millis(16)), &mut ())
            .unwrap();
    }
}
