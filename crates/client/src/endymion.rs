//! The sky behind the article about Endymion. It is the sky of the photograph
//! at the end of it, star by star (see `crates/sky`), and it goes through what
//! the text goes through: where somebody reads decides what hour it is, how old
//! the moon is, and how much of it all has already been understood.
//!
//! Whatever is looked at long enough stops twinkling and gets a number.

use crate::dom::{self, Frames, all, document, find, on, root, set, window, within};
use js_sys::{Array, Uint8Array};
use sky::{Camera, HIGH, LIT, NAMES, RIDGE, Sky, WIDE, chance, moon};
use std::{
    cell::{Cell, RefCell},
    f64::consts::{PI, TAU},
    rc::Rc,
};
use wasm_bindgen::{Clamped, JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    CanvasRenderingContext2d, Event, HtmlCanvasElement, HtmlElement, ImageData, PointerEvent,
};

/// Which part of the photograph stays when the window has another shape. The
/// style sheet says the same about the picture.
const FOCUS: (f64, f64) = (0.52, 0.75);
/// More pixels than this are not worth their time.
const LARGEST: f64 = 3_200_000.0;
const DOTS: usize = 24_000;

const NIGHT: &str = "#0e0a0d";
const PALE: &str = "#efe6d2";
const SPARK: &str = "#ff4397";
const PARTY: [&str; 4] = [SPARK, "#ffc54a", "#54c8ff", PALE];

/// What the sky is like at one moment of the text.
#[derive(Clone, Copy)]
struct Mood([f64; 17]);

const DAY: usize = 0; // age of the moon, counted from a full one
const MOON: usize = 1;
const SUNK: usize = 2; // how far she is below the dune
const STARS: usize = 3;
const LIFE: usize = 4;
const CHART: usize = 5; // how much of the sky is understood
const FIGURES: usize = 6;
const WORDS: usize = 7; // names
const DANCE: usize = 8;
const COURSE: usize = 9; // sun, moon and him, seen from above
const GROWN: usize = 10; // how far the moon is on that
const RAIN: usize = 11;
const CLOUDS: usize = 12;
const HOUR: usize = 13; // before or after the photograph
const DOUBT: usize = 14;
const GLOW: usize = 15;
const FLOCK: usize = 16;

impl std::ops::Index<usize> for Mood {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        &self.0[i]
    }
}

const M: f64 = moon::MONTH;

/// The paragraphs are numbered from zero, and a whole number is the middle of
/// one. Between two of these moments the sky changes evenly.
#[rustfmt::skip]
const STORY: [(f64, [f64; 17]); 27] = [
    //       day   moon sunk star life chrt figs word danc cour grwn rain clds hour dbt  glow flok
    // The stars are dead.
    ( 0.00, [0.0,  0.9, 0.0, 0.9, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ( 0.38, [0.0,  0.9, 0.0, 0.9, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    // He remembers. It rains, then she comes through the clouds, alone.
    ( 0.60, [0.0,  0.0, 0.0, 0.7, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0,-7.0, 0.0, 0.0, 0.6]),
    ( 0.78, [0.0,  0.4, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0,-9.0, 0.0, 0.3, 1.0]),
    ( 1.02, [0.0,  1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0,-9.0, 0.0, 1.0, 1.0]),
    ( 1.30, [0.0,  1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-9.0, 0.0, 1.0, 1.0]),
    // She forgets a little of her light, and then more.
    ( 2.00, [2.2,  1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-8.6, 0.0, 0.9, 1.0]),
    ( 3.00, [6.2,  1.0, 0.0, 0.1, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-8.2, 0.0, 0.8, 1.0]),
    ( 3.60, [8.5,  1.0, 0.0, 0.1, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-8.0, 0.0, 0.8, 0.8]),
    ( 4.30, [14.0, 1.0, 0.0, 0.2, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-7.6, 0.0, 0.6, 0.4]),
    ( 4.65, [M/2., 0.0, 0.0, 0.4, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-7.2, 0.0, 0.0, 0.0]),
    // The stars tell him stories.
    ( 5.00, [M/2., 0.0, 0.0, 1.0, 1.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-4.0, 0.0, 0.0, 0.0]),
    ( 5.60, [M/2., 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0,-2.6, 0.0, 0.0, 0.0]),
    ( 6.00, [M/2., 0.0, 0.0, 1.0, 1.0, 0.1, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,-2.2, 0.0, 0.0, 0.0]),
    ( 6.50, [M/2., 0.0, 0.0, 1.0, 1.0, 0.1, 0.2, 0.0, 0.4, 0.0, 0.0, 0.0, 0.0,-1.9, 0.0, 0.0, 0.0]),
    ( 7.30, [M/2., 0.0, 0.0, 0.9, 1.0, 0.1, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,-1.7, 0.0, 0.0, 0.0]),
    // He sees how it works.
    ( 8.00, [M/2., 0.0, 0.0, 0.7, 1.0, 0.2, 0.0, 0.0, 0.3, 0.2, 0.0, 0.0, 0.0,-1.5, 0.0, 0.0, 0.0]),
    ( 8.50, [M/2., 0.0, 0.0, 0.4, 1.0, 0.2, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,-1.4, 0.0, 0.0, 0.0]),
    ( 9.50, [M/2., 0.0, 0.0, 0.4, 1.0, 0.2, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0,-1.3, 0.0, 0.0, 0.0]),
    // He waits in the dark, and keeps thinking.
    (10.00, [M/2., 0.0, 0.0, 0.1, 0.5, 0.2, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,-1.2, 0.0, 0.0, 0.0]),
    (10.60, [M,    0.0, 0.0, 0.6, 0.6, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-1.1, 0.0, 0.0, 0.0]),
    (11.50, [M,    0.0, 1.0, 0.9, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,-0.9, 0.0, 0.0, 0.0]),
    // No.
    (12.00, [M,    0.0, 1.0, 1.0, 0.5, 0.7, 0.8, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0,-0.8, 1.0, 0.0, 0.0]),
    (12.50, [M,    1.0, 1.0, 0.7, 1.0, 0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-0.6, 0.4, 1.0, 0.0]),
    // There she is, on time.
    (13.10, [M,    1.0, 0.0, 0.5, 0.8, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,-0.2, 0.0, 1.0, 0.0]),
    (13.80, [M,    0.9, 0.0, 0.9, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    (15.00, [M,    0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
];

fn mood(at: f64) -> Mood {
    let after = STORY.partition_point(|m| m.0 <= at);
    if after == 0 {
        return Mood(STORY[0].1);
    }
    let Some(next) = STORY.get(after) else {
        return Mood(STORY[STORY.len() - 1].1);
    };
    let last = STORY[after - 1];
    let t = ease((at - last.0) / (next.0 - last.0));
    Mood(std::array::from_fn(|i| {
        last.1[i] + (next.1[i] - last.1[i]) * t
    }))
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What he works out, and what then spoils it.
const LAWS: [&str; 7] = [
    "M = E − e·sin E",
    "k = (1 + cos i) / 2",
    "T = 29,530 589 d",
    "L = 218,316° + 13,176 396°·t",
    "T² = 4π²·a³ / G(M + m)",
    "F = G·M·m / r²",
    "sin h = sin φ·sin δ + cos φ·cos δ·cos H",
];

/// His body and, loose above it, his head. Nobody in this house has a face.
const HIM: [(i32, i32, i32, i32); 2] = [(-2, -4, 5, 4), (0, -6, 1, 1)];

pub fn start() {
    let Some(stage) = find(".firmament") else {
        return;
    };
    let Some(file) = stage.get_attribute("data-sky") else {
        return;
    };
    spawn_local(async move {
        if let Some(sky) = fetch(&file).await
            && let Some(play) = Play::new(stage, sky)
        {
            play.begin();
        }
    });
}

async fn fetch(file: &str) -> Option<Sky> {
    let response = dom::fetch(file, &web_sys::RequestInit::new()).await?;
    if !response.ok() {
        return None;
    }
    let bytes = JsFuture::from(response.array_buffer().ok()?).await.ok()?;
    Sky::read(&Uint8Array::new(&bytes).to_vec())
}

/// A picture of the moon, drawn again when she has changed.
struct Portrait {
    canvas: HtmlCanvasElement,
    pen: CanvasRenderingContext2d,
    dots: Vec<moon::Dot>,
    drawn: Cell<(f64, f64)>,
}

struct Play {
    stage: HtmlElement,
    canvas: HtmlCanvasElement,
    pen: CanvasRenderingContext2d,
    sky: Sky,
    moon: Portrait,
    parts: Vec<HtmlElement>,
    picture: Option<HtmlElement>,
    still: bool,
    /// How well each star is known, from looking at it.
    known: RefCell<Vec<f32>>,
    pointer: Cell<Option<(f64, f64)>>,
    /// Where in the text the sky is. It follows the reader with some delay.
    at: Cell<Option<f64>>,
    /// The hour it was a moment ago, for the trails of the stars.
    past: Cell<f64>,
    last: Cell<f64>,
}

/// The window, and how the photograph lies in it.
#[derive(Clone, Copy)]
struct View {
    w: f64,
    h: f64,
    scale: f64,
    left: f64,
    top: f64,
    /// Everything that is not in the photograph is measured in these.
    unit: f64,
    /// Where the moon stands, and her radius.
    moon: (f64, f64, f64),
    /// Whether there is space for a sky beside the text.
    wide: bool,
}

impl View {
    fn new(w: f64, h: f64) -> View {
        let scale = (w / WIDE).max(h / HIGH);
        let wide = w > 880.0 && w > h;
        View {
            w,
            h,
            scale,
            left: (w - WIDE * scale) * FOCUS.0,
            top: (h - HIGH * scale) * FOCUS.1,
            unit: (w * h).sqrt().clamp(480.0, 1800.0) / 1000.0,
            moon: if wide {
                (w * 0.715, h * 0.4, (h * 0.27).min(w * 0.18))
            } else {
                (w * 0.5, h * 0.3, (w * 0.34).min(h * 0.19))
            },
            wide,
        }
    }

    fn on(&self, p: (f64, f64)) -> (f64, f64) {
        (self.left + p.0 * self.scale, self.top + p.1 * self.scale)
    }

    fn sees(&self, p: (f64, f64)) -> bool {
        p.0 > -30.0 && p.0 < self.w + 30.0 && p.1 > -30.0 && p.1 < self.h
    }

    /// The edge of the dune, in the window.
    fn ridge(&self, x: f64) -> f64 {
        self.top + sky::ridge((x - self.left) / self.scale) * self.scale
    }
}

impl Play {
    fn new(stage: HtmlElement, sky: Sky) -> Option<Play> {
        let canvas: HtmlCanvasElement = within(&stage, "canvas")?.dyn_into().ok()?;
        let brush = |canvas: &HtmlCanvasElement| {
            canvas
                .get_context("2d")
                .ok()??
                .dyn_into::<CanvasRenderingContext2d>()
                .ok()
        };
        let pen = brush(&canvas)?;
        let other: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
        let known = RefCell::new(vec![0.0; sky.stars.len()]);
        Some(Play {
            pen,
            moon: Portrait {
                pen: brush(&other)?,
                canvas: other,
                dots: moon::dots(DOTS),
                drawn: Cell::new((-1.0, -1.0)),
            },
            parts: all(&root(), ".endymion .part"),
            picture: find(".endymion .revelation"),
            stage,
            canvas,
            sky,
            still: dom::still(),
            known,
            pointer: Cell::new(None),
            at: Cell::new(None),
            past: Cell::new(0.0),
            last: Cell::new(0.0),
        })
    }

    fn begin(self) {
        let play = Rc::new(self);
        let _ = root().class_list().add_1("starlit");
        let frames = {
            let play = play.clone();
            Rc::new(Frames::new(move |now| play.frame(now)))
        };
        frames.wake();
        for name in ["scroll", "resize"] {
            let frames = frames.clone();
            on(&window(), name, move |_: Event| frames.wake());
        }
        {
            let frames = frames.clone();
            on(&document(), "visibilitychange", move |_: Event| {
                frames.wake();
            });
        }
        for name in ["pointermove", "pointerdown"] {
            let (play, frames) = (play.clone(), frames.clone());
            on(&window(), name, move |e: PointerEvent| {
                play.pointer
                    .set(Some((f64::from(e.client_x()), f64::from(e.client_y()))));
                frames.wake();
            });
        }
        on(&document(), "pointerleave", move |_: Event| {
            play.pointer.set(None);
        });
    }

    /// Which paragraph is in the middle of the window, and how far along.
    fn place(&self, view: &View) -> f64 {
        let eye = view.h * if view.wide { 0.5 } else { 0.62 };
        let mut before: Option<(f64, f64)> = None;
        for (i, part) in self.parts.iter().enumerate() {
            let rect = part.get_bounding_client_rect();
            let middle = (rect.top() + rect.bottom()) / 2.0;
            if middle >= eye {
                return match before {
                    Some((n, above)) => n + (eye - above) / (middle - above).max(1.0),
                    None => 0.0,
                };
            }
            before = Some((i as f64, middle));
        }
        // After the last words, one window of silence.
        before.map_or(0.0, |(n, above)| {
            n + ((eye - above) / view.h).clamp(0.0, 1.0)
        })
    }

    /// Draws the sky, and says whether it goes on by itself.
    fn frame(&self, now: f64) -> bool {
        let (w, h) = (
            f64::from(self.stage.client_width()),
            f64::from(self.stage.client_height()),
        );
        let box_ = self.stage.get_bounding_client_rect();
        if w < 1.0 || box_.top() > h || box_.bottom() < 0.0 || document().hidden() {
            self.last.set(0.0);
            return false;
        }
        let view = View::new(w, h);
        let sharp = window()
            .device_pixel_ratio()
            .min((LARGEST / (w * h)).sqrt())
            .max(0.75);
        let (pw, ph) = ((w * sharp).round() as u32, (h * sharp).round() as u32);
        if (self.canvas.width(), self.canvas.height()) != (pw, ph) {
            self.canvas.set_width(pw);
            self.canvas.set_height(ph);
        }

        // The photograph comes last, and then there is nothing left to draw.
        let shown = self.picture.as_ref().map_or(0.0, |p| {
            let top = p.get_bounding_client_rect().top();
            let shown = ease(-top / (h * 0.7));
            set(p, "--shown", &format!("{shown:.3}"));
            shown
        });
        if shown >= 1.0 {
            self.last.set(0.0);
            return false;
        }

        let passed = match self.last.replace(now) {
            0.0 => 0.016,
            last => ((now - last) / 1000.0).clamp(0.0, 0.1),
        };
        let wanted = self.place(&view);
        let at = match self.at.get() {
            _ if self.still => wanted.round(),
            Some(at) => at + (wanted - at) * (1.0 - (-passed * 5.0).exp()),
            None => {
                self.past.set(mood(wanted)[HOUR]);
                wanted
            }
        };
        self.at.set(Some(at));
        let time = if self.still { 0.0 } else { now / 1000.0 };

        let mut mood = mood(at);
        if self.still {
            mood.0[RAIN] = 0.0;
            mood.0[DOUBT] = 0.0;
        } else if at < 0.5 {
            // One quarter after the other, and each as expected.
            mood.0[DAY] = (time / 0.9).floor() % 30.0 * M / 30.0;
        }
        let _ = self.pen.set_transform(sharp, 0.0, 0.0, sharp, 0.0, 0.0);
        let scene = Scene {
            play: self,
            pen: &self.pen,
            view,
            mood,
            at,
            time,
            passed,
            sharp,
            art: self.room_for_art(&view),
            words: self.words(&view),
        };
        scene.draw();
        !self.still
    }

    /// Where words stand in front of the sky, if they have no side of their own.
    fn words(&self, view: &View) -> Vec<(f64, f64)> {
        if view.wide {
            return Vec::new();
        }
        self.parts
            .iter()
            .filter_map(|p| p.first_element_child())
            .map(|p| p.get_bounding_client_rect())
            .filter(|r| r.bottom() > 0.0 && r.top() < view.h)
            .map(|r| (r.top(), r.bottom()))
            .collect()
    }

    /// On narrow windows the words walk over the sky, which steps back then.
    fn room_for_art(&self, view: &View) -> f64 {
        if view.wide {
            return 1.0;
        }
        let (top, bottom) = (view.moon.1 - view.moon.2, view.moon.1 + view.moon.2);
        let covered: f64 = self
            .words(view)
            .iter()
            .map(|w| (w.1.min(bottom) - w.0.max(top)).max(0.0))
            .sum();
        1.0 - 0.8 * ease(covered / (bottom - top) * 2.0)
    }
}

/// One frame.
struct Scene<'a> {
    play: &'a Play,
    pen: &'a CanvasRenderingContext2d,
    view: View,
    mood: Mood,
    at: f64,
    time: f64,
    passed: f64,
    sharp: f64,
    art: f64,
    /// Where words are on narrow windows: from top to bottom.
    words: Vec<(f64, f64)>,
}

impl Scene<'_> {
    fn draw(&self) {
        let (pen, view) = (self.pen, &self.view);
        pen.set_global_alpha(1.0);
        let air = pen.create_linear_gradient(0.0, 0.0, 0.0, view.h);
        let _ = air.add_color_stop(0.0, NIGHT);
        let _ = air.add_color_stop(0.8, "#21130f");
        let _ = air.add_color_stop(1.0, NIGHT);
        pen.set_fill_style_canvas_gradient(&air);
        pen.fill_rect(0.0, 0.0, view.w, view.h);

        // While he doubts, nothing holds still.
        let doubt = self.mood[DOUBT];
        pen.save();
        if doubt > 0.01 {
            let shake = |n: f64| (self.time * n).sin() * (self.time * n * 0.37).cos();
            let _ = pen.translate(shake(41.0) * 7.0 * doubt, shake(53.0) * 5.0 * doubt);
        }
        let camera = Camera::at(self.mood[HOUR]);
        self.graticule(&camera);
        let places = self.stars(&camera);
        self.figures(&places);
        self.names(&camera);
        self.tears();
        self.dance();
        self.moon();
        self.clouds();
        self.course();
        self.laws();
        pen.restore();
        self.desert();
        self.rain();
        pen.set_global_alpha(1.0);
    }

    fn alpha(&self, a: f64) {
        self.pen.set_global_alpha(a.clamp(0.0, 1.0));
    }

    fn line(&self, points: impl Iterator<Item = (f64, f64)>) {
        let mut first = true;
        for (x, y) in points {
            if std::mem::take(&mut first) {
                self.pen.move_to(x, y);
            } else {
                self.pen.line_to(x, y);
            }
        }
    }

    fn circle(&self, x: f64, y: f64, r: f64) {
        self.pen.move_to(x + r, y);
        let _ = self.pen.arc(x, y, r.max(0.0), 0.0, TAU);
    }

    /// The net that astronomers throw over the sky.
    fn graticule(&self, camera: &Camera) {
        let strength = self.mood[CHART] * self.mood[STARS];
        if strength < 0.02 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        pen.begin_path();
        let run = |points: &mut dyn Iterator<Item = (f64, f64)>| {
            let mut down = false;
            for (ra, dec) in points {
                match camera.find(ra, dec).map(|p| view.on(p)) {
                    Some((x, y)) if down => pen.line_to(x, y),
                    Some((x, y)) => {
                        pen.move_to(x, y);
                        down = true;
                    }
                    None => down = false,
                }
            }
        };
        for hour in 0..24 {
            let ra = f64::from(hour) * 15.0;
            run(&mut (-9..=17).map(|d| (ra, f64::from(d) * 5.0)));
        }
        for ring in -4..=8 {
            let dec = f64::from(ring) * 10.0;
            run(&mut (0..=72).map(|a| (f64::from(a) * 5.0, dec)));
        }
        pen.set_stroke_style_str("#8db4ff");
        pen.set_line_width(0.8);
        self.alpha(0.3 * strength * self.art);
        pen.stroke();
    }

    /// All stars, and where they are in the window.
    fn stars(&self, camera: &Camera) -> Vec<Option<(f64, f64)>> {
        let (pen, view, mood) = (self.pen, &self.view, &self.mood);
        let sky = &self.play.sky;
        let places: Vec<_> = sky
            .stars
            .iter()
            .map(|s| {
                camera
                    .place(s.to)
                    .map(|p| view.on(p))
                    .filter(|p| view.sees(*p))
            })
            .collect();

        // When the sky turns fast, it draws circles.
        let hour = mood[HOUR];
        let past = self.play.past.get();
        let past = past + (hour - past) * (1.0 - (-self.passed * 1.8).exp());
        self.play
            .past
            .set(if self.play.still { hour } else { past });
        let turned = (past - hour).clamp(-2.5, 2.5);
        if turned.abs() > 0.03 && !self.play.still && mood[STARS] > 0.02 {
            let steps: Vec<Camera> = (0..=8)
                .map(|i| Camera::at(hour + turned * f64::from(i) / 8.0))
                .collect();
            for (colour, part) in [("#ffe2b8", 0), ("#bcd3ff", 1)] {
                pen.begin_path();
                for star in sky
                    .stars
                    .iter()
                    .filter(|s| s.magnitude < 5.0 && usize::from(s.colour < 0.4) == part)
                {
                    let way = steps.iter().map_while(|c| c.place(star.to));
                    self.line(way.map(|p| view.on(p)));
                }
                pen.set_stroke_style_str(colour);
                pen.set_line_width(1.1);
                self.alpha(0.5 * mood[STARS] * (turned.abs() * 3.0).min(1.0) * self.art);
                pen.stroke();
            }
        }

        let eye = self.play.pointer.get();
        let mut known = self.play.known.borrow_mut();
        // Before he knew the stars, and on paper, looking changes nothing.
        let looks = self.at > 4.6;
        let mut seen: Option<(f64, usize)> = None;
        let reach = 85.0 * view.unit.max(0.8);
        let mut ticks = Vec::new();
        for (i, place) in places.iter().enumerate() {
            let Some((x, y)) = *place else { continue };
            let star = &sky.stars[i];
            if looks && let Some(eye) = eye {
                let far = (eye.0 - x).hypot(eye.1 - y);
                if far < reach {
                    known[i] = (known[i] + (self.passed * 1.6) as f32).min(1.0);
                    if star.magnitude < 5.2 && seen.is_none_or(|s| far < s.0) {
                        seen = Some((far, i));
                    }
                }
            }
            let charted = ((mood[CHART] * 1.3 - chance(i) * 0.9) * 4.0).clamp(0.0, 1.0);
            let dead = if looks {
                charted.max(f64::from(known[i]))
            } else {
                charted
            };
            let bright = ((6.4 - star.magnitude) / 6.4).clamp(0.06, 1.4);
            let wink = 1.0
                + (1.0 - dead)
                    * 0.55
                    * (self.time * (1.3 + 3.0 * chance(i + 40)) + chance(i + 80) * TAU).sin();
            let r = (0.62 + 2.9 * bright.powf(2.0))
                * view.unit.powf(0.5)
                * (1.0 + 0.45 * mood[LIFE] * (1.0 - dead));
            // The photograph saw more than the catalogue has, and must not stand
            // out as a square when it is somewhere else in the sky.
            let faint = ((star.magnitude - 5.3) * 2.0).clamp(0.0, 1.0);
            let away = 1.0 - 0.85 * faint * (mood[HOUR].abs() / 1.2).min(1.0);
            let light = away * mood[STARS] * (0.6 + 0.8 * bright) * self.veil(x);
            pen.set_fill_style_str(if dead > 0.5 {
                "#cfd2da"
            } else if star.colour < 0.15 {
                "#b9d2ff"
            } else if star.colour < 0.75 {
                "#fffaf0"
            } else if star.colour < 1.2 {
                "#ffe0a8"
            } else {
                "#ffb98a"
            });
            self.alpha(light * wink.max(0.15));
            if r < 1.0 {
                pen.fill_rect(x - r, y - r, 2.0 * r, 2.0 * r);
                continue;
            }
            pen.begin_path();
            self.circle(x, y, r);
            pen.fill();
            if dead < 0.9 && bright > 0.4 {
                self.alpha(light * wink * 0.13 * (1.0 - dead));
                pen.begin_path();
                self.circle(x, y, r * 3.4);
                pen.fill();
                if bright > 0.6 {
                    // As eyes and lenses see them.
                    let long = r * (4.5 + 2.0 * wink);
                    self.alpha(light * 0.5 * (1.0 - dead));
                    pen.fill_rect(x - long, y - 0.4, 2.0 * long, 0.8);
                    pen.fill_rect(x - 0.4, y - long, 0.8, 2.0 * long);
                }
            }
            if dead > 0.5 && star.magnitude < 4.3 {
                ticks.push((x, y, r + 3.5));
            }
        }
        pen.begin_path();
        for (x, y, r) in ticks {
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                pen.move_to(x + dx * r, y + dy * r);
                pen.line_to(x + dx * (r + 4.0), y + dy * (r + 4.0));
            }
        }
        pen.set_stroke_style_str("#8db4ff");
        pen.set_line_width(0.9);
        self.alpha(0.75 * mood[STARS] * self.art);
        pen.stroke();

        if let Some((_, i)) = seen
            && mood[STARS] > 0.3
            && known[i] > 0.4
            && let Some((x, y)) = places[i]
        {
            pen.set_font("13px 'Sometype Mono', monospace");
            pen.set_fill_style_str("#a9c6ff");
            self.alpha(0.95);
            let _ = pen.fill_text(&sky::coordinates(&sky.stars[i]), x + 11.0, y - 8.0);
        }
        places
    }

    /// Stars behind words are fainter, where the words have a side of their own.
    fn veil(&self, x: f64) -> f64 {
        if self.view.wide {
            0.3 + 0.7 * ease((x / self.view.w - 0.4) / 0.08)
        } else {
            0.35 + 0.65 * self.art
        }
    }

    fn figures(&self, places: &[Option<(f64, f64)>]) {
        let drawn = self.mood[FIGURES];
        if drawn < 0.01 {
            return;
        }
        let pen = self.pen;
        pen.begin_path();
        let seen = self
            .play
            .sky
            .lines
            .iter()
            .filter_map(|&(a, b)| Some((places[a]?, places[b]?, a, b)));
        for (n, (a, b, i, j)) in seen.enumerate() {
            // One line after the other, each from star to star.
            let t = ease((drawn * 1.6 - (n as f64 / 90.0).min(1.0) * 0.6).clamp(0.0, 1.0));
            if t <= 0.0 {
                continue;
            }
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy).max(1.0);
            let gap = |i: usize| {
                (10.0 - self.play.sky.stars[i].magnitude).max(4.0) * self.view.unit / long
            };
            let (from, to) = (gap(i), 1.0 - gap(j));
            if to <= from {
                continue;
            }
            let to = from + (to - from) * t;
            pen.move_to(a.0 + dx * from, a.1 + dy * from);
            pen.line_to(a.0 + dx * to, a.1 + dy * to);
        }
        let alive = self.mood[LIFE];
        pen.set_stroke_style_str(if alive > 0.5 { "#ffe0a8" } else { "#8db4ff" });
        pen.set_line_width(1.0 + 0.5 * alive);
        self.alpha(0.6 * drawn.min(1.0) * self.art * if self.view.wide { 1.0 } else { 0.8 });
        pen.stroke();
    }

    fn names(&self, camera: &Camera) {
        let strength = self.mood[WORDS];
        if strength < 0.02 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        pen.set_font(&format!(
            "600 {:.1}px 'Cormorant Upright', serif",
            (21.0 * view.unit).max(16.0)
        ));
        pen.set_fill_style_str(PALE);
        for (name, ra, dec) in NAMES {
            let Some((x, y)) = camera.find(ra, dec).map(|p| view.on(p)) else {
                continue;
            };
            let (mx, my, r) = view.moon;
            let long = name.len() as f64 * 9.0;
            let nearest = mx.clamp(x, x + 12.0 + long);
            let hidden = self.mood[MOON] > 0.3 && (nearest - mx).hypot(y + 12.0 - my) < r * 1.14;
            let read = self.words.iter().any(|w| y > w.0 - 36.0 && y < w.1 + 16.0);
            if y > view.ridge(x) - 6.0 || x + long > view.w || hidden || read {
                continue;
            }
            self.alpha(0.9 * strength * self.veil(x) * self.art);
            let _ = pen.fill_text(name, x + 12.0, y + 17.0);
        }
    }

    /// He cries, and the sky does too.
    fn tears(&self) {
        let strength = (1.0 - (self.at - 4.95).abs() / 0.55).clamp(0.0, 1.0);
        if strength <= 0.0 || self.play.still {
            return;
        }
        let pen = self.pen;
        pen.set_stroke_style_str("#fffaf0");
        for i in 0..7 {
            let turn = self.time / 3.1 + f64::from(i) * 0.37;
            let (n, t) = (turn.floor() as usize * 7 + i as usize, turn.fract() * 3.0);
            if t > 1.0 {
                continue;
            }
            let from = (
                self.view.w * (0.25 + 0.8 * chance(n)),
                self.view.h * 0.5 * chance(n + 31),
            );
            let way = (-0.16 * self.view.h, 0.34 * self.view.h);
            let point = |t: f64| (from.0 + way.0 * t, from.1 + way.1 * t);
            for (part, a) in [(0.28, 0.25), (0.14, 0.5), (0.05, 1.0)] {
                pen.begin_path();
                self.line([point((t - part).max(0.0)), point(t)].into_iter());
                pen.set_line_width(1.0 + a);
                self.alpha(strength * a * (t * PI).sin() * self.art);
                pen.stroke();
            }
        }
    }

    /// Systems with thousands of moons become village dances.
    fn dance(&self) {
        let strength = self.mood[DANCE];
        if strength < 0.02 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        let spots: &[(f64, f64, f64)] = if view.wide {
            &[
                (0.70, 0.36, 1.0),
                (0.53, 0.17, 0.42),
                (0.88, 0.15, 0.5),
                (0.91, 0.58, 0.55),
                (0.53, 0.62, 0.48),
                (0.71, 0.73, 0.3),
                (0.79, 0.06, 0.22),
                (0.45, 0.40, 0.22),
            ]
        } else {
            &[
                (0.5, 0.28, 0.9),
                (0.13, 0.12, 0.4),
                (0.88, 0.13, 0.42),
                (0.9, 0.46, 0.4),
                (0.1, 0.48, 0.36),
                (0.5, 0.64, 0.3),
            ]
        };
        let size = view.moon.2 * 1.05;
        for (n, &(x, y, big)) in spots.iter().enumerate() {
            let show = ease(strength * 1.8 - n as f64 * 0.1);
            if show <= 0.0 {
                continue;
            }
            let (x, y, r) = (x * view.w, y * view.h, size * big * show);
            let beat = (self.time * 3.4 + n as f64).sin();
            let lean =
                chance(n + 300) * PI + self.time * 0.05 * if n % 2 == 0 { 1.0 } else { -1.0 };
            // Every second one is a black revolution.
            let black = n % 2 == 1;
            let heart = r * (0.13 + 0.012 * beat);
            self.alpha(0.95 * show * self.art);
            pen.set_fill_style_str(if black { "#000" } else { PARTY[n % 4] });
            pen.begin_path();
            self.circle(x, y, heart);
            pen.fill();
            if black {
                pen.set_stroke_style_str("#ffc54a");
                pen.set_line_width(1.6);
                pen.stroke();
            }
            let rings = if big > 0.6 { 5 } else { 2 + n % 2 };
            for ring in 0..rings {
                let far = r * (0.3 + 0.7 * (ring + 1) as f64 / rings as f64);
                let flat = 0.34 + 0.22 * chance(n * 9 + ring);
                let tilt = lean + ring as f64 * 0.42;
                pen.begin_path();
                let _ = pen.ellipse(x, y, far, far * flat, tilt, 0.0, TAU);
                pen.set_stroke_style_str(PALE);
                pen.set_line_width(0.8);
                self.alpha(0.38 * show * self.art);
                pen.stroke();
                let moons = 2 + (n + ring * 2) % 4 + usize::from(big > 0.6);
                let pace = (1.5 / (far / size + 0.25)) * if ring % 2 == 0 { 0.5 } else { -0.5 };
                for m in 0..moons {
                    let a = m as f64 / moons as f64 * TAU + self.time * pace;
                    // They hop.
                    let hop = 1.0 + 0.05 * (self.time * 6.8 + m as f64 * 2.0).sin().abs();
                    let (ex, ey) = (far * hop * a.cos(), far * hop * flat * a.sin());
                    let (px, py) = (
                        x + ex * tilt.cos() - ey * tilt.sin(),
                        y + ex * tilt.sin() + ey * tilt.cos(),
                    );
                    let dot = (2.4 + 3.2 * chance(n * 31 + ring * 7 + m)) * view.unit * big.sqrt();
                    pen.set_fill_style_str(PARTY[(n + ring + m) % 4]);
                    self.alpha(show * self.art);
                    pen.begin_path();
                    self.circle(px, py, dot);
                    pen.fill();
                }
            }
        }
    }

    fn moon(&self) {
        let (pen, view, mood) = (self.pen, &self.view, &self.mood);
        let strength = mood[MOON] * self.art;
        if strength < 0.01 {
            return;
        }
        let (x, y, r) = view.moon;
        let y = y + mood[SUNK] * (view.ridge(x) + r * 1.1 - y);
        let day = mood[DAY].rem_euclid(M);
        let lit = moon::lit(day);

        if mood[GLOW] > 0.01 {
            let far = r * 3.4;
            if let Ok(halo) = pen.create_radial_gradient(x, y, r * 0.9, x, y, far) {
                let _ = halo.add_color_stop(0.0, "rgba(255,236,200,.34)");
                let _ = halo.add_color_stop(0.25, "rgba(255,214,160,.13)");
                let _ = halo.add_color_stop(1.0, "rgba(255,200,140,0)");
                pen.set_fill_style_canvas_gradient(&halo);
                let breath = 1.0 + 0.06 * (self.time * 0.9).sin();
                self.alpha(mood[GLOW] * lit * strength * breath);
                pen.fill_rect(x - far, y - far, 2.0 * far, 2.0 * far);
            }
        }
        // No star shines through her, not even through the dark part.
        pen.begin_path();
        self.circle(x, y, r * 0.985);
        pen.set_fill_style_str("#17121a");
        self.alpha(mood[MOON]);
        pen.fill();

        self.portrait(day, r);
        pen.save();
        let _ = pen.translate(x, y);
        // She rises lying on her side.
        let _ = pen.rotate(-0.38);
        self.alpha(strength);
        let edge = r * 1.02;
        let _ = pen.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.play.moon.canvas,
            -edge,
            -edge,
            2.0 * edge,
            2.0 * edge,
        );
        pen.restore();

        let chart = mood[CHART] * strength;
        if chart > 0.3 {
            self.verdict(x, y, r, (chart - 0.3) / 0.7);
        }
    }

    /// What is left of her when she has been measured.
    fn verdict(&self, x: f64, y: f64, r: f64, strength: f64) {
        let pen = self.pen;
        pen.set_stroke_style_str("#8db4ff");
        pen.set_line_width(1.0);
        self.alpha(0.8 * strength);
        pen.begin_path();
        self.circle(x, y, r * 1.06);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            self.line(
                [
                    (x + dx * r * 1.06, y + dy * r * 1.06),
                    (x + dx * r * 1.3, y + dy * r * 1.3),
                ]
                .into_iter(),
            );
        }
        for i in 0..72 {
            let a = f64::from(i) / 72.0 * TAU;
            let to = if i % 6 == 0 { 1.12 } else { 1.085 };
            self.line(
                [1.06, to]
                    .map(|k| (x + a.cos() * r * k, y + a.sin() * r * k))
                    .into_iter(),
            );
        }
        pen.stroke();
        pen.set_font("12px 'Sometype Mono', monospace");
        pen.set_fill_style_str("#a9c6ff");
        let day = self.mood[DAY].rem_euclid(M);
        let (x, y) = ((x + r * 0.84).min(self.view.w - 100.0), y + r * 1.0);
        let _ = pen.fill_text(
            &format!("k = {:.3}", moon::lit(day)).replace('.', ","),
            x,
            y,
        );
        if self.at > 12.0 {
            let _ = pen.fill_text("Δt = 0,000 s", x, y + 17.0);
        }
    }

    /// Engraves her as she is tonight.
    fn portrait(&self, day: f64, r: f64) {
        let one = &self.play.moon;
        let size = (2.04 * r * self.sharp).round().max(2.0);
        let (was, large) = one.drawn.get();
        if (was - day).abs() < 0.04 && (large - size).abs() < 0.5 {
            return;
        }
        one.drawn.set((day, size));
        let side = size as usize;
        one.canvas.set_width(size as u32);
        one.canvas.set_height(size as u32);
        let half = size / 2.0;
        let r = half / 1.02;
        // Brightness is the size of a dot, as in print. There are so many that
        // they are faster counted here than drawn by the browser.
        let mut ink = vec![0.0_f32; side * side];
        let sun = moon::sun(day);
        let dot = r * (PI / one.dots.len() as f64).sqrt();
        for d in &one.dots {
            let light = moon::light(d, sun);
            if light <= 0.03 {
                // The dark part still has the light of the earth on it.
                let (x, y) = ((half + d.x * r) as usize, (half + d.y * r) as usize);
                if let Some(pixel) = ink.get_mut(y * side + x) {
                    *pixel += 0.07;
                }
                continue;
            }
            let s = dot * 0.5 * light.powf(0.62);
            let (x, y) = (half + d.x * r, half + d.y * r);
            let covers = |at: usize, middle: f64| {
                let at = at as f64;
                ((at + 1.0).min(middle + s) - at.max(middle - s)).max(0.0) as f32
            };
            for py in (y - s).max(0.0) as usize..=((y + s) as usize).min(side - 1) {
                let high = covers(py, y);
                for px in (x - s).max(0.0) as usize..=((x + s) as usize).min(side - 1) {
                    ink[py * side + px] += high * covers(px, x);
                }
            }
        }
        let pixels: Vec<u8> = ink
            .iter()
            .flat_map(|a| [0xff, 0xf3, 0xd9, (a.min(1.0) * 255.0) as u8])
            .collect();
        if let Ok(print) =
            ImageData::new_with_u8_clamped_array(Clamped(pixels.as_slice()), size as u32)
        {
            let _ = one.pen.put_image_data(&print, 0.0, 0.0);
        }
    }

    /// Clouds in the lines of an engraving. They let go of her slowly.
    fn clouds(&self) {
        let strength = self.mood[CLOUDS];
        if strength < 0.01 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        let (x, y, r) = view.moon;
        let gap = (r / 11.0).max(7.0);
        for (colour, wide, a) in [("#171013", gap * 1.25, 0.94), ("#a8977f", 1.1, 0.55)] {
            pen.begin_path();
            for row in -20_i32..=20 {
                let n = (row + 40) as usize;
                let drift = (1.0 - strength) * r * 4.5 * if row % 2 == 0 { 1.0 } else { -1.0 };
                let sway = (self.time * (0.12 + 0.1 * chance(n)) + chance(n + 9) * TAU).sin();
                let thick = (1.0 - (f64::from(row) / 21.0).powi(2)).sqrt();
                let half = r * (0.9 + 1.1 * chance(n + 60)) * thick;
                let middle = x + drift + sway * r * 0.3 + (chance(n + 90) - 0.5) * r * 1.3;
                let at = y + f64::from(row) * gap;
                let steps = 16;
                self.line((0..=steps).map(|i| {
                    let t = f64::from(i) / f64::from(steps);
                    let wave = (t * 9.0 + n as f64 + self.time * 0.4).sin() * gap * 0.28;
                    (middle - half + 2.0 * half * t, at + wave)
                }));
            }
            pen.set_line_cap("round");
            pen.set_stroke_style_str(colour);
            pen.set_line_width(wide);
            self.alpha(a * ease(strength * 2.0) * self.art);
            pen.stroke();
            pen.set_line_cap("butt");
        }
    }

    /// Sun, moon and him, from above: why she will come back.
    fn course(&self) {
        let strength = self.mood[COURSE] * self.art;
        if strength < 0.02 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        let (x, y, r) = view.moon;
        let way = r * if view.wide { 1.0 } else { 0.95 };
        let grown = self.mood[GROWN];

        // The light comes from the left, in straight lines.
        pen.set_stroke_style_str("#ffc54a");
        pen.set_line_width(1.0);
        let _ = pen.set_line_dash(&Array::of2(&JsValue::from(14.0), &JsValue::from(10.0)));
        pen.set_line_dash_offset(-self.time * 30.0);
        pen.begin_path();
        for i in -3..=3 {
            let at = y + f64::from(i) * way * 0.36;
            self.line([(x - way * 1.8, at), (x - way * 1.42, at)].into_iter());
        }
        self.alpha(0.8 * strength);
        pen.stroke();
        let _ = pen.set_line_dash(&Array::new());

        pen.set_stroke_style_str(PALE);
        pen.begin_path();
        self.circle(x, y, way);
        self.alpha(0.55 * strength);
        pen.stroke();

        // From new to new. She starts between him and the sun.
        let steps = 16;
        let now = grown * f64::from(steps) / 2.0;
        for i in 0..steps {
            let a = PI - f64::from(i) / f64::from(steps) * TAU;
            let (px, py) = (x + way * a.cos(), y + way * a.sin());
            let far = f64::from(i) - now;
            let here = (1.0 - far.abs()).max(0.0);
            let done = f64::from(i) <= now;
            let small = r * (0.066 + 0.05 * here);
            // Above, one half always has light.
            self.alpha(strength * if done { 1.0 } else { 0.35 });
            pen.set_fill_style_str(NIGHT);
            pen.begin_path();
            self.circle(px, py, small);
            pen.fill();
            pen.stroke();
            pen.set_fill_style_str("#fff3d9");
            pen.begin_path();
            let _ = pen.arc(px, py, small, PI / 2.0, 3.0 * PI / 2.0);
            pen.fill();
            // And what he sees of it from the middle.
            if i % 2 == 0 {
                let out = way * 1.24;
                let (px, py) = (x + out * a.cos(), y + out * a.sin());
                let phase = f64::from(i) / f64::from(steps) * M + M / 2.0;
                self.alpha(strength * if done { 1.0 } else { 0.25 });
                self.phase(px, py, r * (0.09 + 0.05 * here), phase);
            }
            if here > 0.0 {
                pen.set_stroke_style_str(SPARK);
                self.alpha(strength * here);
                pen.begin_path();
                self.line([(x, y), (px, py)].into_iter());
                pen.stroke();
                pen.set_stroke_style_str(PALE);
            }
        }
        // His hill.
        pen.set_fill_style_str(NIGHT);
        self.alpha(strength);
        pen.begin_path();
        self.circle(x, y, r * 0.17);
        pen.fill();
        pen.stroke();
        self.him(x, y - r * 0.17, (r * 0.02).max(1.6), SPARK);
    }

    /// A small moon, as an almanac prints it.
    fn phase(&self, x: f64, y: f64, r: f64, days: f64) {
        let pen = self.pen;
        pen.begin_path();
        self.circle(x, y, r);
        pen.set_line_width(0.9);
        pen.stroke();
        let turn = (days / M).rem_euclid(1.0);
        // After the full moon the left half has light, before it the right one.
        let left = turn < 0.5;
        let k = (turn * TAU).cos();
        pen.begin_path();
        let (from, to) = (-PI / 2.0, PI / 2.0);
        let _ = pen.arc_with_anticlockwise(x, y, r, from, to, left);
        let _ = pen.ellipse_with_anticlockwise(
            x,
            y,
            r * k.abs(),
            r,
            0.0,
            to,
            to + if left == (k > 0.0) { -PI } else { PI },
            left == (k > 0.0),
        );
        pen.set_fill_style_str("#fff3d9");
        pen.fill();
    }

    /// The cold functions, written by nobody in particular.
    fn laws(&self) {
        let strength = ease((self.at - 10.55) / 0.3) * ease((12.45 - self.at) / 0.35);
        if strength < 0.02 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        let size = (17.0 * view.unit).clamp(12.0, 24.0);
        pen.set_font(&format!("{size:.1}px 'Sometype Mono', monospace"));
        pen.set_fill_style_str("#a9c6ff");
        let written = ((self.at - 10.6) / 0.9).clamp(0.0, 1.0) * LAWS.len() as f64;
        for (i, law) in LAWS.iter().enumerate() {
            let t = (written - i as f64 * 0.9).clamp(0.0, 1.0);
            let count = law.chars().count();
            let text: String = law.chars().take((t * count as f64) as usize).collect();
            let wide = count as f64 * size * 0.6;
            let space = if view.wide {
                view.w * 0.47
            } else {
                view.w - 32.0
            };
            let left = if view.wide { view.w * 0.5 } else { 16.0 };
            let x = left + (space - wide).max(0.0) * chance(i * 5 + 2);
            let y = view.h * (0.13 + 0.56 / LAWS.len() as f64 * i as f64);
            let jump = self.mood[DOUBT] * 16.0;
            let n = (self.time * 9.0) as usize * 13 + i;
            pen.set_fill_style_str(NIGHT);
            self.alpha(0.72 * strength * self.art * t);
            pen.fill_rect(
                x - 8.0,
                y - size * 1.1,
                text.chars().count() as f64 * size * 0.6 + 16.0,
                size * 1.6,
            );
            pen.set_fill_style_str("#a9c6ff");
            self.alpha(strength * self.art);
            let _ = pen.fill_text(
                &text,
                x + (chance(n) - 0.5) * jump,
                y + (chance(n + 500) - 0.5) * jump,
            );
        }
    }

    /// The dune of the photograph, and who sits on it.
    fn desert(&self) {
        let (pen, view, mood) = (self.pen, &self.view, &self.mood);
        let ridge = || RIDGE.iter().map(|p| view.on(*p));
        let light = (mood[MOON] * (1.0 - mood[SUNK]) * moon::lit(mood[DAY]) * mood[GLOW].max(0.3))
            .clamp(0.0, 1.0);

        self.alpha(1.0);
        pen.set_fill_style_str("#150d0d");
        pen.begin_path();
        self.line(
            [(0.0, view.h + 2.0), (0.0, view.ridge(0.0))]
                .into_iter()
                .chain(ridge().filter(|p| p.0 > 0.0 && p.0 < view.w))
                .chain([(view.w, view.ridge(view.w)), (view.w, view.h + 2.0)]),
        );
        pen.fill();
        // The side that gets the light.
        pen.set_fill_style_str("#a4502a");
        pen.begin_path();
        self.line(
            ridge()
                .filter(|p| p.0 >= view.on((1860.0, 0.0)).0)
                .chain(LIT.iter().map(|p| view.on(*p))),
        );
        self.alpha(0.34 + 0.5 * light);
        pen.fill();
        // Wind in the sand.
        pen.begin_path();
        for k in 1..=9 {
            let deep = f64::from(k).powf(1.35) * 9.0 * view.unit;
            self.line((0..=40).map(|i| {
                let x = f64::from(i) / 40.0 * view.w;
                let wave = (x * 0.006 + f64::from(k) * 1.7).sin() * 2.2 * f64::from(k).sqrt();
                (x, view.ridge(x) + deep + wave)
            }));
        }
        pen.set_stroke_style_str("#d98a5c");
        pen.set_line_width(0.8);
        self.alpha(0.13 + 0.22 * light);
        pen.stroke();

        let cell = (view.h / 300.0).max(1.8) * if view.wide { 1.25 } else { 1.0 };
        let home = view.on((2560.0, 0.0)).0;
        // His sheep. They stay behind when he leaves.
        let flock = mood[FLOCK];
        if flock > 0.01 {
            pen.set_fill_style_str(PALE);
            self.alpha(flock);
            pen.begin_path();
            for i in 0..7_usize {
                let side = if i % 3 == 0 { 1.0 } else { -1.0 };
                let stroll = (self.time * 0.11 + i as f64 * 1.9).sin() * 9.0;
                let away = (1.0 - flock) * 150.0;
                let x = home
                    + side * (26.0 + 19.0 * i as f64 + 12.0 * chance(i) + stroll + away) * cell
                        / 3.0;
                let hop = ((self.time * 1.4 + chance(i + 3) * 9.0).fract() < 0.12) as i32;
                let y = view.ridge(x) - f64::from(hop) * cell;
                let low = ((self.time * 0.6 + chance(i + 7) * 7.0).fract() < 0.5) as i32;
                for (bx, by, bw, bh) in [(-1, -3, 3, 2), (2, -3 + low, 1, 1)] {
                    pen.rect(
                        x + f64::from(bx) * side * cell,
                        y + f64::from(by) * cell,
                        f64::from(bw) * cell * side,
                        f64::from(bh) * cell,
                    );
                }
            }
            pen.fill();
        }
        // Pink is for the living.
        let alive = mood[LIFE] > 0.25 || self.at > 12.1 && self.at < 13.3;
        self.alpha(1.0);
        self.him(
            home,
            view.ridge(home) + cell * 0.5,
            cell,
            if alive { SPARK } else { "#77707a" },
        );
    }

    fn him(&self, x: f64, y: f64, cell: f64, colour: &str) {
        let pen = self.pen;
        pen.set_fill_style_str(colour);
        // His head goes up and down with his breath.
        let breath = self.mood[LIFE] > 0.25 && self.time.rem_euclid(2.4) < 1.2;
        for (i, (bx, by, w, h)) in HIM.into_iter().enumerate() {
            let up = f64::from(i32::from(breath && i == 1));
            pen.fill_rect(
                x + (f64::from(bx) - 0.5) * cell,
                y + (f64::from(by) - up) * cell,
                f64::from(w) * cell,
                f64::from(h) * cell,
            );
        }
    }

    fn rain(&self) {
        let strength = self.mood[RAIN];
        if strength < 0.01 {
            return;
        }
        let (pen, view) = (self.pen, &self.view);
        pen.begin_path();
        let drops = (view.w * view.h / 5200.0) as usize;
        for i in 0..drops {
            let pace = 1.1 + 0.9 * chance(i);
            let t = (self.time * pace + chance(i + 1000)).fract();
            let x = chance(i + 2000) * view.w * 1.2 - view.h * 0.1 * t;
            let y = t * view.h * 1.1 - 30.0;
            if y < view.ridge(x) + view.h * 0.15 * chance(i + 3000) {
                let long = 12.0 + 16.0 * chance(i);
                self.line([(x, y), (x - long * 0.1, y + long)].into_iter());
            }
        }
        pen.set_stroke_style_str("#aebfdb");
        pen.set_line_width(1.0);
        self.alpha(0.45 * strength * (0.3 + 0.7 * self.art));
        pen.stroke();
    }
}
