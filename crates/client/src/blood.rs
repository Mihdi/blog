//! The last sentence about Endymion comes as blood. At first it is no text: a
//! scrawl that looks like handwriting and drifts while it is being written. Then
//! it lets go, flows together into the real letters, and drains out of them, so
//! that they are left white. What runs out hangs from their feet until it is
//! heavy enough to fall.
//!
//! The scrawl is some ten thousand grains. The graphics card moves them
//! (`blood-flow.vert`), adds them up, and draws a skin around the sum
//! (`blood.frag`).
//!
//! The real sentence stays in its place for whoever listens to it, and is shown
//! again when all of this is over, or cannot be done.

use crate::dom::{self, Frames, all, document, on, root, set, sleep, window, within};
use ink::{Drop, cloud, distance, ease, pair, scrawl, soften};
use js_sys::Float32Array;
use sky::chance;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, Event, HtmlCanvasElement, HtmlElement, WebGl2RenderingContext as Gl,
    WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlTexture,
};

/// How long the scrawl takes, in seconds, when the first of it lets go, and how
/// much later the last.
const WRITING: f32 = 2.3;
const HOLD: f32 = 1.9;
const SPREAD: f32 = 1.5;
/// How long a grain travels: as in `blood-flow.vert`.
const TRAVEL: f32 = 1.05;
/// How long a letter is full before it drains, and how long that takes.
const FULL: f32 = 0.22;
const DRAIN: f32 = 0.6;
const MOST_DROPS: usize = 24;
/// Space for what runs, in sizes of a letter: at the sides, and below.
const SIDE: f64 = 0.6;
const BELOW: f64 = 3.2;

pub fn start() {
    if dom::still() {
        return;
    }
    let Some(part) = all(&root(), ".endymion .part").pop() else {
        return;
    };
    let (Some(words), Some(sentence)) = (within(&part, ".words"), within(&part, ".words p")) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        // The letters have to be there, and nobody is at the end yet.
        if let Ok(ready) = document().fonts().ready() {
            let _ = wasm_bindgen_futures::JsFuture::from(ready).await;
        }
        sleep(900).await;
        let Some(wound) = Wound::new(part, words, sentence) else {
            return;
        };
        let wound = Rc::new(wound);
        let frames = {
            let wound = wound.clone();
            Rc::new(Frames::new(move |now| wound.frame(now)))
        };
        let look = move || {
            if wound.look() {
                frames.wake();
            }
        };
        look();
        on(&window(), "scroll", move |_: Event| look());
    });
}

/// One sentence, laid out and ready to bleed.
struct Wound {
    part: HtmlElement,
    words: HtmlElement,
    sentence: HtmlElement,
    canvas: HtmlCanvasElement,
    gl: Gl,
    skin: WebGlProgram,
    flow: WebGlProgram,
    page: RefCell<Page>,
    /// When it began, by the clock of the frames. `None` while it does not run.
    since: Cell<Option<f64>>,
    begun: Cell<bool>,
    drops: RefCell<Vec<Drop>>,
    last: Cell<f32>,
}

/// The letters as they stand in this window.
struct Page {
    /// Of the words on the page, to notice when they move.
    measure: (i32, i32),
    wide: f64,
    high: f64,
    sharp: f64,
    em: f64,
    /// How many grains there are, and the size of the sheet they are added up on.
    grains: i32,
    sheet: (i32, i32),
    film: WebGlFramebuffer,
    drops: Vec<Drop>,
    end: f32,
}

/// A word and where its baseline starts.
struct Word {
    text: String,
    x: f64,
    y: f64,
    wide: f64,
}

impl Wound {
    fn new(part: HtmlElement, words: HtmlElement, sentence: HtmlElement) -> Option<Wound> {
        let canvas: HtmlCanvasElement =
            document().create_element("canvas").ok()?.dyn_into().ok()?;
        canvas.set_class_name("blood");
        canvas.set_attribute("aria-hidden", "true").ok()?;
        let gl: Gl = canvas.get_context("webgl2").ok()??.dyn_into().ok()?;
        // Sums of grains need more than 256 steps.
        gl.get_extension("EXT_color_buffer_float")
            .ok()?
            .or(gl.get_extension("EXT_color_buffer_half_float").ok()?)?;
        let skin = program(&gl, WHOLE, include_str!("blood.frag"))?;
        let flow = program(
            &gl,
            include_str!("blood-flow.vert"),
            include_str!("blood-flow.frag"),
        )?;
        let page = lay(&gl, &canvas, &words, &sentence)?;
        words.append_child(&canvas).ok()?;
        part.class_list().add_1("bleeds").ok()?;
        Some(Wound {
            part,
            words,
            sentence,
            canvas,
            gl,
            skin,
            flow,
            page: RefCell::new(page),
            since: Cell::new(None),
            begun: Cell::new(false),
            drops: RefCell::default(),
            last: Cell::new(0.0),
        })
    }

    /// Whether it begins now. It does so again for whoever goes back up and
    /// returns.
    fn look(&self) -> bool {
        let high = f64::from(root().client_height());
        let top = self.words.get_bounding_client_rect().top();
        if self.begun.get() {
            if top > high {
                self.begun.set(false);
                self.since.set(None);
                let _ = self.part.class_list().remove_1("dry");
            }
            return false;
        }
        if top > high * 0.7 {
            return false;
        }
        self.begun.set(true);
        if self.page.borrow().measure != measure(&self.words) {
            match lay(&self.gl, &self.canvas, &self.words, &self.sentence) {
                Some(page) => *self.page.borrow_mut() = page,
                None => {
                    self.dry();
                    return false;
                }
            }
        }
        *self.drops.borrow_mut() = self.page.borrow().drops.clone();
        self.last.set(0.0);
        self.since.set(Some(f64::NAN));
        true
    }

    fn dry(&self) {
        self.since.set(None);
        let _ = self.part.class_list().add_1("dry");
    }

    fn frame(&self, clock: f64) -> bool {
        let Some(since) = self.since.get() else {
            return false;
        };
        let since = if since.is_nan() { clock } else { since };
        self.since.set(Some(since));
        let page = self.page.borrow();
        let now = ((clock - since) / 1000.0) as f32;
        if now > page.end || self.gl.is_context_lost() || page.measure != measure(&self.words) {
            self.dry();
            return false;
        }
        // Small steps, so that it runs the same on every screen. After a pause
        // there is no need to catch up with all of it.
        let mut drops = self.drops.borrow_mut();
        let mut last = self.last.get().max(now - 1.0);
        while last < now {
            let step = (now - last).min(1.0 / 120.0);
            last += step;
            drops.iter_mut().for_each(|d| d.run(last, step));
        }
        self.last.set(now);
        self.draw(&page, &drops, now);
        true
    }

    fn draw(&self, page: &Page, drops: &[Drop], now: f32) {
        let gl = &self.gl;
        let em = page.em as f32;
        let at = |program: &WebGlProgram, name: &str| gl.get_uniform_location(program, name);
        // The grains, added up.
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&page.film));
        gl.viewport(0, 0, page.sheet.0, page.sheet.1);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE);
        gl.use_program(Some(&self.flow));
        let (wide, high) = (page.wide as f32, page.high as f32);
        gl.uniform2f(at(&self.flow, "size").as_ref(), wide / em, high / em);
        gl.uniform1f(at(&self.flow, "now").as_ref(), now);
        let grain = em * page.sheet.0 as f32 / wide;
        gl.uniform1f(at(&self.flow, "grain").as_ref(), grain);
        gl.draw_arrays(Gl::POINTS, 0, page.grains);

        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.disable(Gl::BLEND);
        let (w, h) = (self.canvas.width() as i32, self.canvas.height() as i32);
        gl.viewport(0, 0, w, h);
        gl.use_program(Some(&self.skin));
        let at = |name: &str| at(&self.skin, name);
        gl.uniform1i(at("letters").as_ref(), 0);
        gl.uniform1i(at("flow").as_ref(), 1);
        gl.uniform2f(at("size").as_ref(), wide, high);
        gl.uniform1f(at("em").as_ref(), em);
        gl.uniform1f(at("now").as_ref(), now);
        gl.uniform1f(at("sharp").as_ref(), page.sharp as f32);
        gl.uniform1i(at("count").as_ref(), drops.len() as i32);
        let places: Vec<f32> = drops
            .iter()
            .flat_map(|d| [d.x * em, d.tail * em, d.head * em, d.seed])
            .collect();
        let shapes: Vec<f32> = drops
            .iter()
            .flat_map(|d| {
                let shape = d.shape();
                // At the very end everything is gone.
                let left = 1.0 - ease((now - page.end + 0.8) / 0.7);
                [shape.head * left, shape.trail * left]
            })
            .collect();
        gl.uniform4fv_with_f32_array(at("drops").as_ref(), &places);
        gl.uniform2fv_with_f32_array(at("shapes").as_ref(), &shapes);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }
}

fn measure(words: &HtmlElement) -> (i32, i32) {
    (words.offset_width(), words.offset_height())
}

/// One triangle that is larger than the canvas.
const WHOLE: &str = "#version 300 es
uniform vec2 size;
out vec2 at;
void main() {
  vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.;
  at = vec2(p.x, 1. - p.y) * size;
  gl_Position = vec4(p * 2. - 1., 0., 1.);
}";

fn program(gl: &Gl, vertex: &str, fragment: &str) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    for (kind, text) in [(Gl::VERTEX_SHADER, vertex), (Gl::FRAGMENT_SHADER, fragment)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, text);
        gl.compile_shader(&shader);
        if let Some(log) = gl.get_shader_info_log(&shader).filter(|l| !l.is_empty()) {
            web_sys::console::warn_1(&JsValue::from(log));
        }
        gl.attach_shader(&program, &shader);
    }
    gl.link_program(&program);
    gl.get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()?
        .then_some(program)
}

/// Where the browser has put every word, from the corner of `.words`.
fn places(words: &HtmlElement, sentence: &HtmlElement, ascent: f64) -> Option<Vec<Word>> {
    let corner = words.get_bounding_client_rect();
    let node: web_sys::Text = sentence.first_child()?.dyn_into().ok()?;
    let text = node.data();
    let range = document().create_range().ok()?;
    let mut out = Vec::new();
    let mut from = 0;
    for piece in text.split(char::is_whitespace) {
        let long = piece.encode_utf16().count() as u32;
        if long > 0 {
            range.set_start(&node, from).ok()?;
            range.set_end(&node, from + long).ok()?;
            let rect = range.get_bounding_client_rect();
            out.push(Word {
                text: piece.to_owned(),
                x: rect.left() - corner.left(),
                y: rect.top() - corner.top() + ascent,
                wide: rect.width(),
            });
        }
        from += long + 1;
    }
    (!out.is_empty()).then_some(out)
}

/// Writes the sentence where the browser has it, and finds out for every spot
/// when the pen gets there and when it is empty again.
fn lay(
    gl: &Gl,
    canvas: &HtmlCanvasElement,
    words: &HtmlElement,
    sentence: &HtmlElement,
) -> Option<Page> {
    let style = window().get_computed_style(sentence).ok()??;
    let get = |name: &str| style.get_property_value(name).unwrap_or_default();
    let em: f64 = get("font-size").trim_end_matches("px").parse().ok()?;
    let font = format!("{} {em}px {}", get("font-weight"), get("font-family"));
    let (side, below) = (SIDE * em, BELOW * em);
    let wide = (f64::from(words.offset_width()) + 2.0 * side).ceil();
    let high = (f64::from(words.offset_height()) + side + below).ceil();
    let sharp = window()
        .device_pixel_ratio()
        .clamp(1.0, 2.0)
        .min((1_500_000.0 / (wide * high)).sqrt());
    let (w, h) = ((wide * sharp) as usize, (high * sharp) as usize);

    let sheet: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    sheet.set_width(w as u32);
    sheet.set_height(h as u32);
    // It is read more than it is drawn on.
    let often = js_sys::Object::new();
    js_sys::Reflect::set(&often, &"willReadFrequently".into(), &true.into()).ok()?;
    let pen: CanvasRenderingContext2d = sheet
        .get_context_with_context_options("2d", &often)
        .ok()??
        .dyn_into()
        .ok()?;
    pen.set_font(&font);
    let ascent = pen.measure_text("x").ok()?.font_bounding_box_ascent();
    let (ww, wh) = (w as f64 / wide, h as f64 / high);
    pen.set_transform(ww, 0.0, 0.0, wh, 0.0, 0.0).ok()?;
    let mut found = places(words, sentence, ascent)?;
    for word in &mut found {
        word.x += side;
        word.y += side;
    }

    // The pen goes along the lines without stopping: baseline, left end, and
    // how far it has come before.
    let mut lines: Vec<(f64, f64, f64)> = Vec::new();
    let (mut before, mut end) = (0.0, 0.0);
    for word in &found {
        if lines.last().is_none_or(|l| (l.0 - word.y).abs() > em * 0.3) {
            before += end;
            lines.push((word.y, word.x, before));
        }
        end = word.x + word.wide - lines.last()?.1 + em * 0.3;
    }
    let length = before + end;
    // How much of the sentence lies before a spot, from 0 to 1.
    let way = |x: f64, line: &(f64, f64, f64)| ((line.2 + x - line.1) / length) as f32;
    // When the blood has arrived there.
    let formed =
        |way: f32, u: f32, v: f32| HOLD + SPREAD * way + 0.16 * cloud(u * 0.9, v * 0.9) + TRAVEL;

    // Accents reach into the line above and tails into the one below, so every
    // line is drawn on its own, and each spot belongs to the nearest.
    let mut cover = vec![0_u8; w * h];
    let mut edge = vec![f32::MIN; w * h];
    let mut owner = vec![0_u8; w * h];
    for (n, line) in lines.iter().enumerate() {
        pen.clear_rect(0.0, 0.0, wide, high);
        for word in found.iter().filter(|o| (o.y - line.0).abs() < em * 0.3) {
            pen.fill_text(&word.text, word.x, word.y).ok()?;
        }
        let top = (((line.0 - em * 1.5) * wh).max(0.0) as usize).min(h - 1);
        let rows = (((line.0 + em * 0.9) * wh) as usize).min(h) - top;
        let pixels = pen
            .get_image_data(0.0, top as f64, w as f64, rows as f64)
            .ok()?;
        let own: Vec<u8> = pixels.data().iter().skip(3).step_by(4).copied().collect();
        for (i, far) in distance(&own, w).into_iter().enumerate() {
            let spot = top * w + i;
            cover[spot] = cover[spot].max(own[i]);
            if far > edge[spot] {
                edge[spot] = far;
                owner[spot] = n as u8;
            }
        }
    }
    let smooth = soften(&cover, w, ((em * sharp * 0.018).round() as usize).max(1));

    let unit = em as f32;
    let mut spots = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        let y = (row as f64 + 0.5) / wh;
        for column in 0..w {
            let x = (column as f64 + 0.5) / ww;
            let spot = row * w + column;
            let line = &lines[usize::from(owner[spot])];
            let low = ((y - line.0 + em * 0.72) / em).clamp(-0.1, 1.05) as f32;
            let (u, v) = (x as f32 / unit, y as f32 / unit);
            let at = formed(way(x, line), u, v);
            // The surface is never level, and some letters empty sooner.
            let slosh = 0.11 * cloud(u * 2.6 + 40.0, v * 1.3) + 0.03 * cloud(u * 9.0, v * 3.0);
            spots.extend([
                smooth[spot],
                (edge[spot] / sharp as f32).clamp(-30.0, 30.0),
                at,
                at + FULL + low * DRAIN + slosh,
            ]);
        }
    }

    // Every word is scrawled, and every grain of that gets a place in its letters.
    let mut grains: Vec<f32> = Vec::new();
    let mut thread = 0.0;
    for (n, word) in found.iter().enumerate() {
        let Some(line) = lines.iter().find(|l| (l.0 - word.y).abs() < em * 0.3) else {
            continue;
        };
        let (left, foot) = ((word.x / em) as f32, (word.y / em) as f32);
        let path = scrawl(&word.text, (word.wide / em) as f32, chance(n + 71) as f32);
        let from: Vec<(f32, f32)> = path
            .iter()
            .enumerate()
            .map(|(i, nib)| {
                let off = |k: usize| (chance(n * 7919 + i * 2 + k) as f32 - 0.5) * 0.012;
                (left + nib.x + off(0), foot + nib.y + off(1))
            })
            .collect();
        let mut ink = Vec::new();
        for row in (((word.y - em * 1.2) * wh) as usize)..(((word.y + em * 0.5) * wh) as usize) {
            for column in (((word.x - em * 0.1) * ww) as usize)
                ..(((word.x + word.wide + em * 0.1) * ww) as usize)
            {
                let spot = row * w + column;
                if row < h
                    && column < w
                    && cover[spot] > 127
                    && lines[usize::from(owner[spot])] == *line
                {
                    let (x, y) = ((column as f64 + 0.5) / ww, (row as f64 + 0.5) / wh);
                    ink.push(((x / em) as f32, (y / em) as f32));
                }
            }
        }
        for (i, to) in pair(&from, &ink).into_iter().enumerate() {
            let (x, y) = from[i];
            let to = ink.get(to).copied().unwrap_or((x, y));
            // The pen follows its thread, not the line of the text.
            let along = i as f32 / from.len() as f32;
            let at = way(word.x + word.wide * f64::from(along), line);
            let born = WRITING * (at + 0.06 * (1.0 - (-at * 14.0).exp()));
            let leaves = formed(way(f64::from(to.0) * em, line), to.0, to.1) - TRAVEL;
            thread += ink::GRAIN;
            grains.extend([x, y, to.0, to.1, born, leaves, path[i].press, thread]);
        }
        thread += 3.0;
    }

    let drained = |x: f64, line: &(f64, f64, f64)| {
        formed(way(x, line), (x / em) as f32, (line.0 / em) as f32)
    };
    let drops = feet(&found, &lines, &edge, (w, h), (ww, wh), em, &drained);
    let end = HOLD + SPREAD + TRAVEL + FULL + DRAIN + 2.2;

    canvas.set_width(w as u32);
    canvas.set_height(h as u32);
    for (name, value) in [
        ("left", -side),
        ("top", -side),
        ("width", wide),
        ("height", high),
    ] {
        set(canvas, name, &format!("{value}px"));
    }
    set(canvas, "max-width", "none");
    paper(gl, &spots, w as i32, h as i32)?;
    // The sum is smooth, so it does not need every pixel.
    let fine = sharp.min((100.0 / em).max(1.0));
    let sheet = ((wide * fine) as i32, (high * fine) as i32);
    let film = film(gl, sheet)?;
    pour(gl, &grains)?;
    Some(Page {
        measure: measure(words),
        wide,
        high,
        sharp,
        em,
        grains: (grains.len() / 8) as i32,
        sheet,
        film,
        drops,
        end,
    })
}

/// Hands the letters to the graphics card.
fn paper(gl: &Gl, spots: &[f32], w: i32, h: i32) -> Option<()> {
    sheet(gl, Gl::TEXTURE0, (w, h), Some(spots)).map(|_| ())
}

/// A texture in one of the slots, in place of the one that was there.
fn sheet(gl: &Gl, slot: u32, (w, h): (i32, i32), spots: Option<&[f32]>) -> Option<WebGlTexture> {
    gl.active_texture(slot);
    if let Ok(old) = gl.get_parameter(Gl::TEXTURE_BINDING_2D)
        && let Ok(old) = old.dyn_into::<WebGlTexture>()
    {
        gl.delete_texture(Some(&old));
    }
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA16F as i32,
        w,
        h,
        0,
        Gl::RGBA,
        Gl::FLOAT,
        spots.map(Float32Array::from).as_deref(),
    )
    .ok()?;
    for (name, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
    }
    Some(texture)
}

/// What the grains are added up on.
fn film(gl: &Gl, size: (i32, i32)) -> Option<WebGlFramebuffer> {
    let texture = sheet(gl, Gl::TEXTURE1, size, None)?;
    let film = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&film));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&texture),
        0,
    );
    (gl.check_framebuffer_status(Gl::FRAMEBUFFER) == Gl::FRAMEBUFFER_COMPLETE).then_some(film)
}

/// Hands over the grains. They stay as they are; only the time changes.
fn pour(gl: &Gl, grains: &[f32]) -> Option<()> {
    if let Ok(old) = gl.get_parameter(Gl::ARRAY_BUFFER_BINDING)
        && let Ok(old) = old.dyn_into::<WebGlBuffer>()
    {
        gl.delete_buffer(Some(&old));
    }
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&gl.create_buffer()?));
    gl.buffer_data_with_array_buffer_view(
        Gl::ARRAY_BUFFER,
        &Float32Array::from(grains),
        Gl::STATIC_DRAW,
    );
    for slot in 0..2 {
        gl.enable_vertex_attrib_array(slot);
        gl.vertex_attrib_pointer_with_i32(slot, 4, Gl::FLOAT, false, 32, slot as i32 * 16);
    }
    Some(())
}

/// Finds places under the letters where blood can gather: the lowest points of
/// strokes that stand on the line.
fn feet(
    words: &[Word],
    lines: &[(f64, f64, f64)],
    edge: &[f32],
    (w, h): (usize, usize),
    (ww, wh): (f64, f64),
    em: f64,
    drained: &impl Fn(f64, &(f64, f64, f64)) -> f32,
) -> Vec<Drop> {
    let inside = |x: f64, y: f64| {
        let (column, row) = ((x * ww) as usize, (y * wh) as usize);
        column < w && row < h && edge[row * w + column] > 0.3
    };
    let mut drops: Vec<Drop> = Vec::new();
    for (n, word) in words.iter().enumerate() {
        let Some(line) = lines.iter().find(|l| (l.0 - word.y).abs() < em * 0.3) else {
            continue;
        };
        // Most words keep what they have.
        let wanted = match word.text.chars().count() {
            0..=2 => usize::from(chance(n + 3) < 0.15),
            3..=6 => usize::from(chance(n + 3) < 0.6),
            _ => 2,
        };
        for k in 0..wanted {
            // Tries a few spots and takes the first good one.
            let found = (0..24).find_map(|i| {
                let t = (k as f64 + chance(n * 977 + k * 61 + i)) / wanted as f64;
                let x = word.x + word.wide * t;
                let down = em * 0.03;
                let y = (0..12)
                    .map(|s| word.y + em * 0.06 - em * 0.015 * f64::from(s))
                    .find(|y| inside(x, *y))?;
                // Something has to stand on it.
                let free = drops.iter().all(|d| {
                    (f64::from(d.x) * em - x).abs() > em * 0.24
                        || (f64::from(d.foot) * em - y).abs() > em * 2.5
                });
                (free && inside(x, y - down * 1.6)).then_some((x, y))
            });
            if let Some((x, y)) = found
                && drops.len() < MOST_DROPS
            {
                let at = drained(x, line) + 0.1 + 0.25 * chance(n * 31 + k) as f32;
                let plenty = 0.55 + 1.15 * chance(n * 57 + k * 5 + 1).powf(1.5);
                drops.push(Drop::new(
                    (x / em) as f32,
                    (y / em) as f32 - 0.02,
                    (at, at + FULL + DRAIN * 0.8),
                    plenty as f32,
                    chance(n * 13 + k + 400) as f32,
                ));
            }
        }
    }
    drops
}
