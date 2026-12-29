//! Two strays in the walls. When it is quiet they come out and walk along one
//! edge of the window. They have no face, so all they are is what they do: the
//! large one stops when the pointer is near and wants to know, both run when it
//! is too near, and the small one is always late.
//!
//! Every step leaves a mark. Its colour is the note that the step would make,
//! and with the sound on it does. Links answer in the same way.

use crate::{
    dom::{self, Frames, all, closest, on, root, set, sleep, window},
    sound,
};
use js_sys::{Array, Function, Object, Reflect};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, PointerEvent};

/// Pixels between a stray and the edge it walks on.
const GAP: f64 = 16.0;
/// How far one step goes.
const STEP: f64 = 12.0;

#[derive(Clone, Copy)]
struct Walk {
    /// 0 bottom, 1 right, 2 top, 3 left.
    side: u8,
    forward: bool,
    /// How far along the edge the large one is, and the small one.
    at: f64,
    behind: f64,
    /// The small one only sets off once it notices.
    hurrying: bool,
    /// Until when they stand still.
    rest: f64,
    /// How much longer something interesting stays interesting.
    patience: f64,
    last: f64,
    afraid: bool,
    beat: i64,
}

fn dice() -> f64 {
    js_sys::Math::random()
}

pub fn start() {
    let strays = all(&root(), ".stray");
    let [large, small] = strays.as_slice() else {
        return;
    };
    if dom::still() {
        return;
    }
    let echoes = Rc::new(Echoes {
        marks: all(&root(), ".echoes i"),
        next: Cell::new(0),
    });
    answers(&echoes);

    let walk = Rc::new(Cell::new(None::<Walk>));
    let pointer = Rc::new(Cell::new((-999.0, -999.0)));
    for event in ["pointermove", "pointerdown"] {
        let pointer = pointer.clone();
        on(&window(), event, move |e: PointerEvent| {
            pointer.set((f64::from(e.client_x()), f64::from(e.client_y())));
        });
    }
    let frames = {
        let (walk, large, small) = (walk.clone(), large.clone(), small.clone());
        Frames::new(move |now| {
            let next = walk
                .get()
                .and_then(|w| step(w, now, pointer.get(), &large, &small, &echoes));
            walk.set(next);
            if next.is_none() {
                for stray in [&large, &small] {
                    let _ = stray.class_list().remove_3("out", "resting", "curious");
                }
            }
            next.is_some()
        })
    };
    let (large, small) = (large.clone(), small.clone());
    wasm_bindgen_futures::spawn_local(async move {
        sleep(4000).await;
        loop {
            // Never while somebody reads.
            if walk.get().is_none() && !root().class_list().contains("reading") {
                walk.set(Some(Walk {
                    side: (dice() * 4.0) as u8,
                    forward: dice() < 0.5,
                    at: -40.0,
                    behind: -110.0,
                    hurrying: true,
                    rest: 0.0,
                    patience: 5.0,
                    last: 0.0,
                    afraid: false,
                    beat: 0,
                }));
                for stray in [&large, &small] {
                    let _ = stray.class_list().add_1("out");
                }
                frames.wake();
            }
            sleep(16_000 + (dice() * 20_000.0) as i32).await;
        }
    });
}

fn step(
    mut w: Walk,
    now: f64,
    pointer: (f64, f64),
    large: &HtmlElement,
    small: &HtmlElement,
    echoes: &Echoes,
) -> Option<Walk> {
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

    let place = |at: f64| {
        // Whole steps only.
        let at = (at / STEP).floor() * STEP;
        let along = if w.forward { at } else { length - at };
        match w.side {
            0 => (along, height - GAP, 0),
            1 => (width - GAP, along, -90),
            2 => (along, GAP, 180),
            _ => (GAP, along, 90),
        }
    };
    let (x, y, _) = place(w.at);
    let away = (x - pointer.0).hypot(y - pointer.1);
    w.afraid |= away < 80.0;
    let curious = !w.afraid && away < 260.0 && w.patience > 0.0;
    if curious {
        w.patience -= seconds;
    }
    let resting = !w.afraid && (curious || now < w.rest);
    if !resting {
        w.at += seconds * if w.afraid { 640.0 } else { 80.0 };
        // Every few seconds it stops for no reason.
        if dice() < seconds * 0.3 {
            w.rest = now + 900.0 + dice() * 2600.0;
        }
    }
    let gap = w.at - w.behind;
    w.hurrying = if w.hurrying { gap > 40.0 } else { gap > 120.0 };
    if w.hurrying {
        w.behind += seconds * if w.afraid { 560.0 } else { 190.0 };
    }
    let _ = large.class_list().toggle_with_force("resting", resting);
    let _ = large.class_list().toggle_with_force("curious", curious);
    let _ = small.class_list().toggle_with_force("resting", !w.hurrying);

    // Every third step can be heard. Where it lands decides the note.
    let beat = (w.at / (3.0 * STEP)).floor() as i64;
    if beat != w.beat && w.at > 0.0 && w.at < length {
        w.beat = beat;
        let note = (w.at / length * sound::NOTES as f64) as usize;
        echoes.ring(x, y, note);
    }
    for (stray, at) in [(large, w.at), (small, w.behind)] {
        let (x, y, angle) = place(at);
        set(
            stray,
            "transform",
            &format!("translate({x:.1}px,{y:.1}px) rotate({angle}deg)"),
        );
    }
    (w.behind < length + 40.0).then_some(w)
}

/// Links have a note too, made from what they say.
fn answers(echoes: &Rc<Echoes>) {
    let echoes = echoes.clone();
    let last = RefCell::new(None::<HtmlElement>);
    on(&root(), "pointerover", move |e: PointerEvent| {
        let link = closest(&e, "a, button, summary");
        if link == *last.borrow() {
            return;
        }
        if let Some(link) = link.as_ref().filter(|_| e.pointer_type() == "mouse") {
            let said = link.text_content().unwrap_or_default();
            let sum: u32 = said
                .chars()
                .filter(|c| c.is_alphanumeric())
                .map(u32::from)
                .sum();
            // Not on top of what one is about to read.
            let b = link.get_bounding_client_rect();
            let x = if b.left() > 40.0 {
                b.left() - 18.0
            } else {
                b.right() + 18.0
            };
            echoes.ring(x, b.top() + b.height() / 2.0, sum as usize % sound::NOTES);
        }
        last.replace(link);
    });
}

struct Echoes {
    marks: Vec<HtmlElement>,
    next: Cell<usize>,
}

impl Echoes {
    fn ring(&self, x: f64, y: f64, note: usize) {
        sound::note(note);
        let Some(mark) = self.marks.get(self.next.get()) else {
            return;
        };
        self.next.set((self.next.get() + 1) % self.marks.len());
        // The same note in another octave has the same colour.
        let _ = mark.set_attribute("data-tone", &(note % 5).to_string());
        mark.set_class_name(match note * 3 / sound::NOTES {
            0 => "low",
            1 => "",
            _ => "high",
        });
        let size = 1.0 - note as f64 / sound::NOTES as f64 * 0.55;
        let at = format!("translate({x:.0}px,{y:.0}px)");
        let frame = |scale: f64, opacity: f64| {
            let frame = Object::new();
            let _ = Reflect::set(
                &frame,
                &"transform".into(),
                &format!("{at} scale({:.2})", scale * size).into(),
            );
            let _ = Reflect::set(&frame, &"opacity".into(), &opacity.into());
            frame
        };
        let frames = Array::of2(&frame(0.25, 0.9), &frame(1.0, 0.0));
        let timing = Object::new();
        let _ = Reflect::set(&timing, &"duration".into(), &900.into());
        let _ = Reflect::set(&timing, &"easing".into(), &"steps(6)".into());
        let element: &Element = mark;
        if let Ok(animate) = Reflect::get(element, &"animate".into())
            && let Ok(animate) = animate.dyn_into::<Function>()
        {
            let _ = animate.call2(element, &frames, &timing);
        }
    }
}
