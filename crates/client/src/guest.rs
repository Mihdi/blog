//! The lizard in the walls. When nobody bothers it, it comes out, follows one
//! edge of the window with a few stops, and leaves. It runs from the pointer.

use crate::dom::{self, Frames, find, on, root, set, sleep, window};
use std::{cell::Cell, rc::Rc};
use web_sys::{HtmlElement, PointerEvent};

/// Pixels between the lizard and the edge it follows.
const GAP: f64 = 24.0;

#[derive(Clone, Copy)]
struct Walk {
    /// 0 bottom, 1 right, 2 top, 3 left.
    side: u8,
    forward: bool,
    /// How far along the edge.
    at: f64,
    /// Until when it stands still.
    rest: f64,
    last: f64,
    afraid: bool,
}

fn dice() -> f64 {
    js_sys::Math::random()
}

pub fn start() {
    let Some(lizard) = find(".lizard") else {
        return;
    };
    if dom::still() {
        return;
    }
    let walk = Rc::new(Cell::new(None::<Walk>));
    let pointer = Rc::new(Cell::new((-999.0, -999.0)));
    for event in ["pointermove", "pointerdown"] {
        let pointer = pointer.clone();
        on(&window(), event, move |e: PointerEvent| {
            pointer.set((f64::from(e.client_x()), f64::from(e.client_y())));
        });
    }
    let frames = {
        let (walk, lizard) = (walk.clone(), lizard.clone());
        Frames::new(move |now| {
            let next = walk
                .get()
                .and_then(|w| step(w, now, pointer.get(), &lizard));
            walk.set(next);
            if next.is_none() {
                let _ = lizard.class_list().remove_2("out", "resting");
            }
            next.is_some()
        })
    };
    wasm_bindgen_futures::spawn_local(async move {
        sleep(4000).await;
        loop {
            // Never while somebody reads.
            if walk.get().is_none() && !root().class_list().contains("reading") {
                walk.set(Some(Walk {
                    side: (dice() * 4.0) as u8,
                    forward: dice() < 0.5,
                    at: -50.0,
                    rest: 0.0,
                    last: 0.0,
                    afraid: false,
                }));
                let _ = lizard.class_list().add_1("out");
                frames.wake();
            }
            sleep(16_000 + (dice() * 20_000.0) as i32).await;
        }
    });
}

fn step(mut w: Walk, now: f64, pointer: (f64, f64), lizard: &HtmlElement) -> Option<Walk> {
    let (width, height) = (
        f64::from(root().client_width()),
        window().inner_height().ok()?.as_f64()?,
    );
    let length = if w.side.is_multiple_of(2) {
        width
    } else {
        height
    };
    let seconds = if w.last == 0.0 {
        0.0
    } else {
        ((now - w.last) / 1000.0).min(0.05)
    };
    w.last = now;

    let along = if w.forward { w.at } else { length - w.at };
    let turn = if w.forward { 0.0 } else { 180.0 };
    let (x, y, angle) = match w.side {
        0 => (along, height - GAP, turn),
        1 => (width - GAP, along, 90.0 + turn),
        2 => (along, GAP, turn),
        _ => (GAP, along, 90.0 + turn),
    };
    if (x - pointer.0).hypot(y - pointer.1) < 110.0 {
        w.afraid = true;
    }
    let resting = now < w.rest && !w.afraid;
    let _ = lizard.class_list().toggle_with_force("resting", resting);
    if !resting {
        w.at += seconds * if w.afraid { 620.0 } else { 85.0 };
        // Every few seconds it stops to look around.
        if dice() < seconds * 0.35 {
            w.rest = now + 700.0 + dice() * 2600.0;
        }
    }
    set(
        lizard,
        "transform",
        &format!("translate({x:.1}px,{y:.1}px) rotate({angle}deg)"),
    );
    (w.at < length + 60.0).then_some(w)
}
