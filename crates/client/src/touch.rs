//! What the creatures do when somebody touches them. Each kind has its own way:
//! two squares are never alone, the large one falls apart and has to collect
//! itself, the small one is many, the corner rolls, the gap and the crystal
//! stretch, and signs answer each other with light. Everywhere else, a click is a
//! cracker.

use crate::{
    dom::{self, all, animate, document, find, on, root, set, sleep, window},
    sound,
};
use std::{
    cell::{Cell, RefCell},
    f64::consts::TAU,
};
use wasm_bindgen::JsCast;
use web_sys::{DomRect, Element, HtmlElement, MouseEvent, PointerEvent};

const WHO: &str = ".critter, .stray, .floater, .glow";

fn dice() -> f64 {
    js_sys::Math::random()
}

pub fn start() {
    let Some(stage) = find(".echoes").filter(|_| !dom::still()) else {
        return;
    };
    let touched = RefCell::new((0, 0.0));
    trail(stage.clone());
    on(&document(), "click", move |e: MouseEvent| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let at = (f64::from(e.client_x()), f64::from(e.client_y()));
        startle_lamp();
        if matches!(
            target.closest("a, button, input, textarea, .corridor"),
            Ok(None)
        ) {
            burst(&stage, at);
        }
        // In a room that one is not in, a click means "go there".
        if matches!(
            target.closest(".room:not(.current), a, button"),
            Ok(Some(_))
        ) {
            return;
        }
        let Ok(Some(who)) = target.closest(WHO) else {
            return;
        };
        if who.class_list().contains("away") {
            return;
        }
        let kind = (0..7).find(|k| {
            who.class_list().contains(&format!("k{k}"))
                || matches!(who.query_selector(&format!(".k{k}")), Ok(Some(_)))
        });
        sound::say(kind);
        if who.class_list().contains("glow") {
            windows(&who, at);
            return;
        }
        let Some(body) = seen(&who) else {
            return;
        };
        neighbours(&who);
        match kind {
            Some(0) => eyes(&stage, &who, &body, at),
            Some(1) => fall_apart(&stage, &who, &body),
            Some(2) => multiply(&stage, &who, &body),
            Some(3) => pose(&who, ROLL, 1100.0),
            _ => pose(&who, STRETCH, 1000.0),
        }
        // Three times in a row is enough for anybody.
        if who.class_list().contains("stray") {
            let now = js_sys::Date::now();
            let mut touched = touched.borrow_mut();
            let count = if now - touched.1 < 9000.0 {
                touched.0 + 1
            } else {
                1
            };
            *touched = (count % 3, now);
            if count == 3 {
                let _ = who.class_list().add_1("afraid");
            }
        }
    });
}

type Moves = &'static [(f64, &'static str, f64)];

const ROLL: Moves = &[
    (0.0, "none", 1.0),
    (0.12, "scale(1.25,.7)", 1.0),
    (0.3, "translateY(-24px) rotate(90deg)", 1.0),
    (0.5, "rotate(180deg)", 1.0),
    (0.7, "translateY(-14px) rotate(270deg)", 1.0),
    (0.88, "rotate(360deg)", 1.0),
    (1.0, "rotate(360deg)", 1.0),
];
const STRETCH: Moves = &[
    (0.0, "none", 1.0),
    (0.15, "scale(.4,2.6)", 1.0),
    (0.4, "scale(3.4,.4)", 1.0),
    (0.55, "scale(.6,1.8)", 1.0),
    (0.7, "scale(1.7,.7)", 1.0),
    (1.0, "none", 1.0),
];
const HOP: Moves = &[
    (0.0, "none", 1.0),
    (0.25, "translateY(-22px)", 1.0),
    (0.5, "none", 1.0),
    (0.75, "translateY(-12px)", 1.0),
    (1.0, "none", 1.0),
];

/// Moves the drawing and leaves the walk to the style sheet.
fn pose(who: &Element, moves: Moves, ms: f64) {
    for i in ["", ".two"] {
        if let Ok(Some(pose)) = who.query_selector(&format!(".pose{i}")) {
            // The poses take turns being visible, so the opacity stays theirs.
            dom::animate_shape(&pose, moves, ms, 0.0, "steps(4)");
        }
    }
}

/// Where the drawing is on the screen, without the empty space around it.
fn seen(who: &Element) -> Option<DomRect> {
    let body = who
        .query_selector(".pose")
        .ok()??
        .get_bounding_client_rect();
    (body.width() > 0.0).then_some(body)
}

/// Whoever lives on the same wall saw that.
fn neighbours(who: &Element) {
    let Ok(Some(wall)) = who.closest(".mural") else {
        return;
    };
    let Ok(others) = wall.query_selector_all(".critter") else {
        return;
    };
    for other in (0..others.length()).filter_map(|i| others.get(i)?.dyn_into::<Element>().ok()) {
        if !other.is_same_node(Some(who)) {
            pose(&other, HOP, 700.0);
        }
    }
}

/// The creature is gone for a while; the bits on the stage are what is left.
fn leave(who: &Element, ms: i32) {
    let _ = who.class_list().add_1("away");
    let who = who.clone();
    wasm_bindgen_futures::spawn_local(async move {
        sleep(ms).await;
        let _ = who.class_list().remove_1("away");
    });
}

fn colour(who: &Element) -> String {
    let fill = who.query_selector(".pose").ok().flatten().and_then(|pose| {
        let style = window().get_computed_style(&pose).ok()??;
        style.get_property_value("fill").ok()
    });
    fill.unwrap_or_else(|| "currentColor".into())
}

/// Puts `count` elements on the stage that disappear after `ms`.
fn bits(stage: &HtmlElement, class: &str, count: usize, ms: i32) -> Vec<HtmlElement> {
    let bits: Vec<HtmlElement> = (0..count)
        .filter_map(|_| document().create_element("b").ok()?.dyn_into().ok())
        .collect();
    for bit in &bits {
        bit.set_class_name(class);
        let _ = stage.append_child(bit);
    }
    let done = bits.clone();
    wasm_bindgen_futures::spawn_local(async move {
        sleep(ms).await;
        done.iter().for_each(|bit| bit.remove());
    });
    bits
}

fn go(x: f64, y: f64) -> String {
    format!("translate({x:.0}px,{y:.0}px)")
}

/// Twenty-five squares on the floor. They find each other again, all but one.
fn fall_apart(stage: &HtmlElement, who: &Element, body: &DomRect) {
    const MS: f64 = 2600.0;
    let paint = colour(who);
    let (w, h) = (body.width() / 5.0, body.height() / 5.0);
    let floor = window()
        .inner_height()
        .ok()
        .and_then(|h| h.as_f64())
        .unwrap_or(800.0)
        - h;
    for (i, bit) in bits(stage, "", 25, 3300).iter().enumerate() {
        set(bit, "background", &paint);
        set(bit, "width", &format!("{:.1}px", w + 0.5));
        set(bit, "height", &format!("{:.1}px", h + 0.5));
        let (col, row) = ((i % 5) as f64, (i / 5) as f64);
        let (x, y) = (body.left() + col * w, body.top() + row * h);
        let far = (col - 2.0) * (14.0 + 26.0 * dice()) + (dice() - 0.5) * 60.0;
        let up = 30.0 + 90.0 * dice();
        let down = (body.bottom() - h + 40.0 * dice()).min(floor);
        // One was thrown further, and is late.
        let late = i == 11;
        let far = if late {
            far + 150.0 * (dice() - 0.5).signum()
        } else {
            far
        };
        let home = if late { 0.97 } else { 0.72 + 0.16 * dice() };
        let land = go(x + far, down);
        animate(
            bit,
            &[
                (0.0, &go(x, y), 1.0),
                (0.12, &go(x + far * 0.5, y - up), 1.0),
                (0.26, &land, 1.0),
                (0.31, &go(x + far * 1.05, down - 8.0), 1.0),
                (0.36, &land, 1.0),
                (home - 0.2, &land, 1.0),
                (home, &go(x, y), 1.0),
                (1.0, &go(x, y), 1.0),
            ],
            MS,
            0.0,
            "steps(5)",
        );
        // Nothing is left on the stage between the last frame and the clean-up.
        set(bit, "opacity", "0");
    }
    leave(who, MS as i32 - 40);
}

/// Nine small ones, a dance, and only one again.
fn multiply(stage: &HtmlElement, who: &Element, body: &DomRect) {
    const MS: f64 = 1900.0;
    let paint = colour(who);
    let (x, y) = (body.left(), body.top());
    let r = (body.width() * 2.6).max(44.0);
    for (i, bit) in bits(stage, "", 9, 2300).iter().enumerate() {
        set(bit, "background", &paint);
        set(bit, "width", &format!("{:.1}px", body.width()));
        set(bit, "height", &format!("{:.1}px", body.height()));
        set(bit, "opacity", "0");
        let ring = |turn: f64, r: f64| {
            let angle = (i as f64 / 9.0 + turn) * TAU;
            go(x + r * angle.cos(), y + r * angle.sin())
        };
        animate(
            bit,
            &[
                (0.0, &go(x, y), 1.0),
                (0.2, &ring(0.0, r), 1.0),
                (0.38, &ring(0.12, r), 1.0),
                (0.5, &ring(0.12, r * 1.5), 1.0),
                (0.72, &ring(-0.2, r), 1.0),
                (0.92, &go(x, y), 1.0),
                (1.0, &go(x, y), 1.0),
            ],
            MS,
            0.0,
            "steps(4)",
        );
    }
    leave(who, MS as i32 - 40);
}

/// They open wide, and then it turns out how many there are.
fn eyes(stage: &HtmlElement, who: &Element, body: &DomRect, at: (f64, f64)) {
    let (x, y) = (body.left() + body.width() / 2.0, body.top());
    let paint = colour(who);
    let r = f64::from(root().client_width()).min(900.0) * 0.36;
    for (i, pair) in bits(stage, "pair", 16, 4200).iter().enumerate() {
        // A sunflower spreads them without any two on top of each other.
        let angle = i as f64 * 2.399_963 + dice() * 0.3;
        let away = r * ((i as f64 + 1.6) / 17.0).sqrt();
        let (px, py) = (x + away * angle.cos(), y + away * angle.sin() * 0.8);
        let look = ((at.0 - px) / 22.0).clamp(-7.0, 7.0);
        let size = 0.7 + dice() * 0.9;
        let open =
            |dx: f64, lid: f64| format!("{} scale({size:.2},{:.2})", go(px + dx, py), size * lid);
        set(pair, "color", &paint);
        set(pair, "opacity", "0");
        animate(
            pair,
            &[
                (0.0, &open(0.0, 0.05), 0.0),
                (0.06, &open(0.0, 1.0), 1.0),
                (0.3, &open(0.0, 1.0), 1.0),
                (0.36, &open(look, 1.0), 1.0),
                (0.6, &open(look, 1.0), 1.0),
                (0.63, &open(look, 0.1), 1.0),
                (0.66, &open(look, 1.0), 1.0),
                (0.94, &open(look, 1.0), 1.0),
                (1.0, &open(look, 0.05), 0.0),
            ],
            2300.0,
            350.0 + away * 2.0 + dice() * 300.0,
            "steps(3)",
        );
    }
    // And whoever was touched gets out of the way.
    let wide: Moves = &[
        (0.0, "none", 1.0),
        (0.1, "scale(1.3,2.2)", 1.0),
        (0.35, "scale(1.3,2.2)", 1.0),
        (0.45, "scale(1,.1)", 1.0),
        (0.9, "scale(1,.1)", 1.0),
        (1.0, "none", 1.0),
    ];
    pose(who, wide, 3200.0);
}

/// A knock on one gate, or a finger on one sign. Its light answers, and then
/// the whole wall does.
fn windows(who: &Element, at: (f64, f64)) {
    let Ok(Some(wall)) = who.closest(".life") else {
        return;
    };
    let Ok(all) = wall.query_selector_all(".glow") else {
        return;
    };
    let middle = |e: &Element| {
        let b = e.get_bounding_client_rect();
        (b.left() + b.width() / 2.0, b.top() + b.height() / 2.0)
    };
    for glow in (0..all.length()).filter_map(|i| all.get(i)?.dyn_into::<Element>().ok()) {
        let (x, y) = middle(&glow);
        let own = glow.is_same_node(Some(who));
        let delay = if own {
            0.0
        } else {
            700.0 + (x - at.0).hypot(y - at.1) * 1.8
        };
        animate(
            &glow,
            &[
                (0.0, "none", 0.0),
                (0.03, "none", 1.0),
                (0.06, "none", 0.2),
                (0.1, "none", 1.0),
                (0.94, "none", 1.0),
                (1.0, "none", 0.0),
            ],
            if own { 5200.0 } else { 2600.0 },
            delay,
            "steps(1)",
        );
        if let Ok(Some(look)) = glow.query_selector(".look") {
            let side = if own { 0.0 } else { (at.0 - x).signum() * 8.0 };
            let there = format!("translateX({side}px)");
            animate(
                &look,
                &[
                    (0.0, "none", 1.0),
                    (0.25, &there, 1.0),
                    (0.6, &there, 0.0),
                    (0.65, &there, 1.0),
                    (1.0, &there, 1.0),
                ],
                if own { 5200.0 } else { 2600.0 },
                delay,
                "steps(1)",
            );
        }
    }
}

/// The pointer burns like a fuse while it moves, except over a text.
fn trail(stage: HtmlElement) {
    let last = Cell::new((0.0, 0.0, 0.0));
    on(&window(), "pointermove", move |e: PointerEvent| {
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        let (now, (then, px, py)) = (js_sys::Date::now(), last.get());
        if now - then < 45.0
            || (x - px).hypot(y - py) < 14.0
            || e.pointer_type() != "mouse"
            || root().class_list().contains("reading")
        {
            return;
        }
        last.set((now, x, y));
        for bit in bits(&stage, "ember", 1, 760) {
            let (dx, dy) = ((dice() - 0.5) * 46.0, 24.0 + 46.0 * dice());
            set(&bit, "opacity", "0");
            animate(
                &bit,
                &[
                    (0.0, &go(x, y), 1.0),
                    (0.5, &go(x + dx * 0.7, y + dy * 0.3), 1.0),
                    (1.0, &format!("{} scale(.3)", go(x + dx, y + dy)), 0.6),
                ],
                700.0,
                0.0,
                "steps(4)",
            );
        }
    });
}

/// A cracker: one flash of coloured light, and streaks.
fn burst(stage: &HtmlElement, at: (f64, f64)) {
    let here = go(at.0, at.1);
    for flash in bits(stage, "flash", 1, 700) {
        set(&flash, "opacity", "0");
        animate(
            &flash,
            &[
                (0.0, &format!("{here} scale(.3)"), 0.9),
                (0.25, &format!("{here} scale(1)"), 0.8),
                (1.0, &format!("{here} scale(1.15)"), 0.0),
            ],
            620.0,
            0.0,
            "linear",
        );
    }
    let turn = dice();
    for (i, bit) in bits(stage, "streak", 16, 900).iter().enumerate() {
        let angle = (i as f64 / 16.0 + turn + 0.03 * dice()) * TAU;
        let far = 70.0 + 150.0 * dice();
        let on_the_way = |share: f64, long: f64| {
            format!(
                "{} rotate({angle:.2}rad) scale({long},1)",
                go(
                    at.0 + far * share * angle.cos(),
                    at.1 + far * share * angle.sin() + 40.0 * share * share
                )
            )
        };
        set(bit, "opacity", "0");
        animate(
            bit,
            &[
                (0.0, &on_the_way(0.1, 0.3), 1.0),
                (0.35, &on_the_way(0.7, 1.6), 1.0),
                (1.0, &on_the_way(1.0, 0.15), 1.0),
            ],
            480.0 + 300.0 * dice(),
            0.0,
            "steps(6)",
        );
    }
}

/// The sparks around the light do not like clicks.
fn startle_lamp() {
    for one in all(&root(), ".flutter") {
        let side = if dice() < 0.5 { -1.0 } else { 1.0 };
        let far = go(side * (180.0 + 160.0 * dice()), -120.0 - 160.0 * dice());
        animate(
            &one,
            &[
                (0.0, &go(side * 40.0, -20.0), 1.0),
                (0.25, &far, 1.0),
                (0.3, &far, 0.0),
                (0.6, &far, 0.0),
                (0.65, &far, 1.0),
                (1.0, &go(side * 52.0, 0.0), 1.0),
            ],
            2400.0,
            0.0,
            "steps(5)",
        );
    }
}
