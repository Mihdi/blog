//! Every wall has something to play with, and nobody says so. A touch on the
//! wall itself, and not on somebody who lives there, starts it: squares grow by
//! their rule, moons fill, numbers light their row and their column, stars turn
//! inside out or turn like a lock, the sky hurries, and on the plan with the
//! two holes, visitors make holes of their own.

use crate::{
    dom::{self, animate, document, set, sleep},
    sound,
    touch::{bits, dice, go},
};
use js_sys::{Array, Function, Reflect};
use std::{cell::RefCell, f64::consts::TAU, fmt::Write};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

/// The side of a mural, in its own units.
const SIDE: f64 = 1200.0;

type Point = (f64, f64);

thread_local! {
    /// The holes that visitors made and that are still open.
    static HOLES: RefCell<Vec<(HtmlElement, Point)>> = const { RefCell::new(Vec::new()) };
}

/// Holes stay on the wall they are in, so they close when somebody leaves it.
pub fn leave() {
    for (hole, _) in HOLES.with_borrow_mut(std::mem::take) {
        close(hole, 0);
    }
}

/// Plays with the wall that was touched at `at`. Answers whether the wall has
/// taken care of everything itself.
pub fn play(stage: &HtmlElement, target: &Element, at: Point) -> bool {
    let Ok(Some(wall)) = target.closest(".room.current .mural") else {
        return false;
    };
    let Ok(Some(art)) = wall.query_selector(".mural-art") else {
        corridor(stage, &wall, at);
        return false;
    };
    let frame = art.get_bounding_client_rect();
    let scale = (frame.width() / SIDE).max(frame.height() / SIDE);
    if scale <= 0.0 {
        return false;
    }
    let on_wall = |x: f64, from: f64, size: f64| (x - from - size / 2.0) / scale + SIDE / 2.0;
    let p = (
        on_wall(at.0, frame.left(), frame.width()),
        on_wall(at.1, frame.top(), frame.height()),
    );
    match art.get_attribute("data-wall").as_deref() {
        Some("rule") => rule(&art, p),
        Some("phases") => moons(&art, p),
        Some("kamea") => sums(&art, p),
        Some("crystal") => stars(&art, at),
        Some("seal") => lock(&art),
        Some("circle" | "astrolabe") => hurry(&art),
        Some("portals") => {
            holes(stage, at);
            return true;
        }
        _ => return false,
    }
    false
}

/// A few notes, one after the other.
fn tune(notes: &'static [usize], pause: i32) {
    wasm_bindgen_futures::spawn_local(async move {
        for k in notes {
            sound::note(*k, 0.4);
            sleep(pause).await;
        }
    });
}

/// Something that is on the wall for a while, in the colour of the living.
fn grow(art: &Element, drawing: &str, ms: i32) {
    let Ok(group) = document().create_element_ns(Some("http://www.w3.org/2000/svg"), "g") else {
        return;
    };
    let _ = group.set_attribute("class", "life");
    group.set_inner_html(drawing);
    let _ = art.append_child(&group);
    wasm_bindgen_futures::spawn_local(async move {
        sleep(ms).await;
        group.remove();
    });
}

/// A new first square, and everything that follows from it.
fn rule(art: &Element, at: Point) {
    const CELL: f64 = SIDE / 50.0;
    const ROWS: usize = 18;
    let (left, top) = ((at.0 / CELL).floor() * CELL, (at.1 / CELL).floor() * CELL);
    let mut row = vec![false; 2 * ROWS + 3];
    row[ROWS + 1] = true;
    let mut out = String::new();
    for y in 0..ROWS {
        let _ = write!(out, "<path class=\"grown\" style=\"--i:{}\" d=\"", y * 110);
        for (x, _) in row.iter().enumerate().filter(|(_, on)| **on) {
            let _ = write!(
                out,
                "M{:.1} {:.1}h21v21h-21z",
                left + (x as f64 - ROWS as f64 - 1.0) * CELL + 1.5,
                top + y as f64 * CELL + 1.5
            );
        }
        out.push_str("\"/>");
        let above = |i: usize| row.get(i).copied().unwrap_or(false);
        row = (0..row.len())
            .map(|i| (i > 0 && above(i - 1)) != (above(i) || above(i + 1)))
            .collect();
    }
    grow(art, &out, 5200);
    tune(&[2, 3, 5, 4, 6, 8, 7, 9], 220);
}

/// The moon that was touched is full, and then the ones around it are.
fn moons(art: &Element, at: Point) {
    const SIZE: f64 = SIDE / 7.0;
    let first = ((at.0 / SIZE).floor() + 0.5, (at.1 / SIZE).floor() + 0.5);
    let mut out = String::new();
    for i in 0..49 {
        let (x, y) = (f64::from(i % 7) + 0.5, f64::from(i / 7) + 0.5);
        let far = (x - first.0).hypot(y - first.1);
        let _ = write!(
            out,
            "<circle class=\"grown\" style=\"--i:{:.0};--for:.9s\" cx=\"{:.0}\" cy=\"{:.0}\" r=\"54\"/>",
            far * 260.0,
            x * SIZE,
            y * SIZE
        );
    }
    grow(art, &out, 3600);
    tune(&[4, 5, 6, 8], 260);
}

/// Every row has the same sum as every column. These two are proud of it.
fn sums(art: &Element, at: Point) {
    let Some(n) = art
        .query_selector("[data-n]")
        .ok()
        .flatten()
        .and_then(|grid| grid.get_attribute("data-n")?.parse::<i32>().ok())
    else {
        return;
    };
    let cell = SIDE / f64::from(n);
    let (col, row) = ((at.0 / cell) as i32, (at.1 / cell) as i32);
    let mut out = String::new();
    for k in 0..n {
        for (x, y, far) in [(k, row, k - col), (col, k, k - row)] {
            let _ = write!(
                out,
                "<rect class=\"grown\" style=\"--i:{};--for:1.8s\" x=\"{:.0}\" y=\"{:.0}\" width=\"{3:.0}\" height=\"{3:.0}\"/>",
                far.abs() * 90,
                (f64::from(x) + 0.28) * cell,
                (f64::from(y) + 0.28) * cell,
                cell * 0.44
            );
        }
    }
    grow(art, &out, 3400);
    tune(&[3, 5, 7, 9], 180);
}

/// The closest star turns inside out and stays like that until it is touched
/// again. The others only show that they could.
fn stars(art: &Element, at: Point) {
    let Ok(all) = art.query_selector_all(".flip") else {
        return;
    };
    let mut all: Vec<(f64, Element)> = (0..all.length())
        .filter_map(|i| all.get(i)?.dyn_into::<Element>().ok())
        .map(|star| {
            let b = star.get_bounding_client_rect();
            let (x, y) = (b.left() + b.width() / 2.0, b.top() + b.height() / 2.0);
            ((x - at.0).hypot(y - at.1), star)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (far, star)) in all.iter().enumerate() {
        if i == 0 {
            let _ = star.class_list().toggle("held");
        } else {
            let there = [
                (0.0, "none", 0.0),
                (0.2, "none", 1.0),
                (0.7, "none", 1.0),
                (1.0, "none", 0.0),
            ];
            animate(star, &there, 1100.0, 150.0 + far * 1.8, "steps(3)");
        }
    }
    tune(&[5, 7, 6, 9], 170);
}

/// Every star turns by one point, the next one the other way, like the rings
/// of a lock. Afterwards, everything looks as before.
fn lock(art: &Element) {
    let Ok(rings) = art.query_selector_all(".tide") else {
        return;
    };
    // How many points they have is written in their outlines.
    let points = art
        .query_selector(".tide path")
        .ok()
        .flatten()
        .and_then(|star| star.get_attribute("d"))
        .map_or(7, |d| d.matches(['M', 'L']).count().max(1));
    for i in 0..rings.length() {
        let Some(ring) = rings.get(i).and_then(|r| r.dyn_into::<Element>().ok()) else {
            continue;
        };
        let turn = 360.0 / points as f64 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let there = format!("rotate({turn}deg)");
        let moves = [(0.0, "rotate(0deg)", 1.0), (1.0, there.as_str(), 1.0)];
        dom::animate_shape(&ring, &moves, 900.0, f64::from(i) * 130.0, "steps(9)");
    }
    tune(&[0, 2, 1, 3, 5], 260);
}

/// The wheels run as if a day were over in a moment, and remember the time.
fn hurry(art: &Element) {
    let Ok(wheels) = art.query_selector_all(".turn") else {
        return;
    };
    let running: Vec<JsValue> = (0..wheels.length())
        .filter_map(|i| {
            let wheel = wheels.get(i)?;
            let list = method(&wheel, "getAnimations")?.call0(&wheel).ok()?;
            Some(Array::from(&list).to_vec())
        })
        .flatten()
        .collect();
    let pace = move |rate: f64| {
        for one in &running {
            if let Some(f) = method(one, "updatePlaybackRate") {
                let _ = f.call1(one, &rate.into());
            }
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        for (rate, ms) in [(12.0, 250), (40.0, 1700), (16.0, 350), (6.0, 350), (1.0, 0)] {
            pace(rate);
            sleep(ms).await;
        }
    });
    tune(&[2, 4, 6, 5, 7], 240);
}

fn method(of: &JsValue, name: &str) -> Option<Function> {
    Reflect::get(of, &name.into()).ok()?.dyn_into().ok()
}

/// Somebody was waiting to run down the corridor.
fn corridor(stage: &HtmlElement, wall: &Element, at: Point) {
    let frame = wall.get_bounding_client_rect();
    let middle = (
        frame.left() + frame.width() / 2.0,
        frame.top() + frame.height() / 2.0,
    );
    for (i, bit) in bits(stage, "runner", 3, 4200).iter().enumerate() {
        let late = i as f64 * 330.0 + if i == 2 { 500.0 } else { 0.0 };
        let step = |share: f64, hop: f64| {
            let size = 1.0 - share * 0.86;
            format!(
                "{} scale({size:.2})",
                go(
                    at.0 + (middle.0 - at.0) * share,
                    at.1 + (middle.1 - at.1) * share - hop * size
                )
            )
        };
        let moves: Vec<(f64, String, f64)> = (0..=16)
            .map(|k| {
                let t = f64::from(k) / 16.0;
                let hop = if k % 2 == 1 { 20.0 } else { 0.0 };
                (t, step(t.sqrt(), hop), if k == 16 { 0.0 } else { 1.0 })
            })
            .collect();
        let moves: Vec<_> = moves.iter().map(|(t, m, o)| (*t, m.as_str(), *o)).collect();
        set(bit, "opacity", "0");
        animate(bit, &moves, 2400.0, late, "steps(1)");
    }
    tune(&[7, 9, 8, 7, 5, 4], 210);
}

/// The first touch makes a hole, and the second one makes the other side of
/// it. Then somebody falls out of one and into the other, faster and faster.
fn holes(stage: &HtmlElement, at: Point) {
    let ready = HOLES.with_borrow_mut(|open| {
        open.retain(|(hole, _)| hole.is_connected());
        if open.len() >= 2 {
            for (hole, _) in open.drain(..) {
                close(hole, 0);
            }
        }
        let class = if open.is_empty() { "hole" } else { "hole out" };
        let made = bits(stage, class, 1, 30_000).pop()?;
        set(&made, "transform", &go(at.0, at.1));
        open.push((made, at));
        Some(open.clone()).filter(|open| open.len() == 2)
    });
    let Some(ready) = ready else {
        tune(&[3], 0);
        return;
    };
    tune(&[3, 6, 5, 8], 160);
    let (into, out) = (ready[0].1, ready[1].1);
    const TIMES: [f64; 7] = [1300.0, 1050.0, 850.0, 680.0, 540.0, 430.0, 340.0];
    let all: f64 = TIMES.iter().sum();
    // Two of them, and the small one is always a little late.
    for (class, late, size) in [("runner", 0.0, 1.0), ("runner", 260.0, 0.6)] {
        let Some(one) = bits(stage, class, 1, (all + late) as i32 + 2400).pop() else {
            continue;
        };
        set(&one, "opacity", "0");
        let mut start = 300.0 + late;
        for ms in TIMES {
            flight(&one, out, into, size, ms, start);
            start += ms;
        }
        // The last time there is nobody to catch them.
        let side = if dice() < 0.5 { -1.0 } else { 1.0 };
        let away = (out.0 + side * (200.0 + 200.0 * dice()), out.1 + 900.0);
        flight(&one, out, away, size, 1100.0, start);
    }
    for (hole, _) in ready {
        close(hole, all as i32 + 900);
    }
}

/// Out of one place and down into another, in a curve and not without a turn.
fn flight(one: &Element, from: Point, to: Point, size: f64, ms: f64, delay: f64) {
    let up = 70.0 + (from.1 - to.1).max(0.0) * 0.4;
    let moves: Vec<(f64, String, f64)> = (0..=12)
        .map(|k| {
            let t = f64::from(k) / 12.0;
            let x = from.0 + (to.0 - from.0) * t;
            let y = from.1 + (to.1 - from.1) * t - 4.0 * up * t * (1.0 - t);
            let small = size * ((t * 12.0).min((1.0 - t) * 12.0) * 0.5 + 0.2).min(1.0);
            let turn = (t * 4.0).round() / 4.0 * TAU;
            let shape = format!("{} rotate({turn:.2}rad) scale({small:.2})", go(x, y));
            (t, shape, if k == 12 { 0.0 } else { 1.0 })
        })
        .collect();
    let easing = if ms > 600.0 { "steps(1)" } else { "steps(2)" };
    // Several flights of one creature wait, and none may touch it too early.
    let one = one.clone();
    wasm_bindgen_futures::spawn_local(async move {
        sleep(delay as i32).await;
        let moves: Vec<_> = moves.iter().map(|(t, m, o)| (*t, m.as_str(), *o)).collect();
        animate(&one, &moves, ms, 0.0, easing);
    });
}

fn close(hole: HtmlElement, ms: i32) {
    wasm_bindgen_futures::spawn_local(async move {
        sleep(ms).await;
        let _ = hole.class_list().add_1("closed");
        sleep(400).await;
        hole.remove();
    });
}
