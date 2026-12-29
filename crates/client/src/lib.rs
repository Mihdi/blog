//! What the server cannot do: falling, light, sound and forms that move.
//! Every page works without this; each part looks for the elements it needs
//! and stays out of the way when they are not there.

mod admin;
mod dom;
mod guest;
mod letter;
mod light;
mod plan;
mod print;
mod reading;
mod rooms;
mod sound;
mod touch;
mod visits;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    let root = dom::root();
    let _ = root.class_list().add_1("js");
    light::start();
    letter::start();
    reading::start();
    walls();
    admin::start();
    rooms::start();
    if dom::find("main.house").is_none() || dom::still() {
        print::light();
        light::changed(print::light);
    }
    plan::start();
    guest::start();
    touch::start();
    visits::start();
}

/// On long pages the walls step aside while one walks down.
fn walls() {
    if dom::find(".prose, .postbox, .whole").is_none() {
        return;
    }
    let position = || dom::window().scroll_y().unwrap_or(0.0);
    let last = std::cell::Cell::new(position());
    dom::on(&dom::window(), "scroll", move |_: web_sys::Event| {
        let now = position();
        if (now - last.get()).abs() > 8.0 {
            let down = now > last.get() && now > 200.0;
            let _ = dom::root().class_list().toggle_with_force("downward", down);
            last.set(now);
        }
    });
}
