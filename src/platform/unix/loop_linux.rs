//! Linux: the StatusNotifierItem serves D-Bus on its own thread, so a plain channel is enough
//! here. No GTK and no libappindicator are needed.

use super::app::{App, Flow};
use std::sync::mpsc::channel;
use std::sync::Arc;

pub fn run() {
    let (tx, rx) = channel();
    let mut app = App::new(Arc::new(move |e| {
        let _ = tx.send(e);
    }));
    app.start();
    while let Ok(event) = rx.recv() {
        if app.handle(event) == Flow::Exit {
            break;
        }
    }
}
