//! macOS: AppKit event loop on the main thread (via tao), no Dock icon.

use super::app::{App, Event, Flow};
use std::sync::Arc;
use tao::event::{Event as LoopEvent, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};

pub fn run() {
    let mut event_loop = EventLoopBuilder::<Event>::with_user_event().build();
    // A menu bar utility: no Dock icon and no app menu, also when started outside a .app bundle.
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();
    let mut app = App::new(Arc::new(move |e| {
        let _ = proxy.send_event(e);
    }));

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            // The status item may only be created once the loop is running.
            LoopEvent::NewEvents(StartCause::Init) => app.start(),
            LoopEvent::UserEvent(e) => {
                if app.handle(e) == Flow::Exit {
                    *flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}
