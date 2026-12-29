//! The home page: rooms inside rooms, and scrolling as falling.
//!
//! The page has a tall, empty track, so scrolling is the browser's own, with
//! any device. The scroll position gives a depth and `spiral::place` gives each
//! room its place for that depth. More rooms are fetched on the way down. Once
//! there are no more, the last door opens on the first room and the scroll
//! position quietly goes back to the top, so the fall never ends.

use crate::{
    dom::{self, Frames, Later, all, document, find, on, set, window, within},
    light, print, sound,
};
use js_sys::encode_uri_component as encode;
use spiral::{Similarity, door, ease_depth, place};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::JsCast;
use web_sys::{
    Event, HtmlElement, HtmlInputElement, KeyboardEvent, MouseEvent, RequestInit, ScrollBehavior,
    ScrollToOptions,
};

/// How many windows of scrolling lie between two rooms.
const STRIDE: f64 = 1.35;
/// How many doors deep one can see.
const SIGHT: i64 = 3;

struct House {
    main: HtmlElement,
    rooms: Vec<HtmlElement>,
    dial: Option<HtmlElement>,
    /// Where the next rooms are, or nothing once all are here.
    next: Option<String>,
    fetching: bool,
    /// The depth on screen, which follows the scroll position smoothly.
    depth: f64,
    last_frame: f64,
    here: i64,
    laps: u32,
    width: f64,
    height: f64,
    mirrored: bool,
    query: (String, String),
}

type Shared = Rc<RefCell<House>>;

pub fn start() {
    let Some(main) = find("main.house") else {
        return;
    };
    if dom::still() {
        stack(main);
        return;
    }
    let root = dom::root();
    let house = Rc::new(RefCell::new(House {
        rooms: Vec::new(),
        dial: find(".depth"),
        next: None,
        fetching: false,
        depth: 0.0,
        last_frame: 0.0,
        here: -1,
        laps: 0,
        width: 1.0,
        height: 1.0,
        mirrored: root.get_attribute("dir").as_deref() == Some("rtl"),
        query: (value_of("#q"), value_of("input[name=tag]")),
        main,
    }));
    let _ = root.class_list().add_1("deep");
    {
        let mut h = house.borrow_mut();
        if let Some(dial) = &h.dial {
            dial.set_hidden(false);
        }
        h.collect();
        h.measure();
        h.depth = ease_depth(h.raw());
        h.draw();
    }

    let frames = {
        let house = house.clone();
        Rc::new(Frames::new(move |now| House::frame(&house, now)))
    };
    let window = window();
    {
        let frames = frames.clone();
        on(&window, "scroll", move |_: Event| frames.wake());
    }
    {
        let (house, frames) = (house.clone(), frames.clone());
        on(&window, "resize", move |_: Event| {
            let mut h = house.borrow_mut();
            let raw = h.raw();
            h.measure();
            let top = raw * h.stride();
            drop(h);
            scroll(top, false);
            house.borrow().reprint();
            frames.wake();
        });
    }
    // Words have another size once their font is here.
    if let Ok(ready) = document().fonts().ready() {
        let house = house.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(ready).await;
            house.borrow().rooms.iter().for_each(fit);
        });
    }
    {
        let house = house.clone();
        light::changed(move || house.borrow().reprint());
    }
    sound::start();
    doors(&house);
    keys(&house);
    search(&house, &frames);
    restore(house, frames);
}

fn value_of(selector: &str) -> String {
    find(selector)
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map_or_else(String::new, |i| i.value())
}

fn scroll(top: f64, smooth: bool) {
    let options = ScrollToOptions::new();
    options.set_top(top);
    options.set_behavior(if smooth {
        ScrollBehavior::Smooth
    } else {
        ScrollBehavior::Instant
    });
    window().scroll_to_with_scroll_to_options(&options);
}

impl House {
    fn stride(&self) -> f64 {
        STRIDE * self.height
    }

    fn raw(&self) -> f64 {
        window().scroll_y().unwrap_or(0.0).max(0.0) / self.stride()
    }

    fn closed(&self) -> bool {
        self.next.is_none()
    }

    /// Reads the rooms that are on the page now.
    fn collect(&mut self) {
        for copy in all(&self.main, "[data-copy]") {
            copy.remove();
        }
        self.rooms = all(&self.main, ".room");
        self.next = all(&self.main, ".batch")
            .last()
            .and_then(|b| b.get_attribute("data-next"));
        // A small house still needs enough rooms to look into, so it repeats.
        if self.closed() && !self.rooms.is_empty() {
            let real = self.rooms.len();
            while self.rooms.len() < SIGHT as usize + 2 {
                let original = &self.rooms[self.rooms.len() % real];
                let Ok(copy) = original.clone_node_with_deep(true) else {
                    break;
                };
                let copy: HtmlElement = copy.unchecked_into();
                let _ = copy.set_attribute("data-copy", "");
                let _ = copy.set_attribute("aria-hidden", "true");
                copy.set_inert(true);
                print::forget(&copy);
                let _ = copy.class_list().remove_1("shaded");
                for print in all(&copy, ".print") {
                    print.remove();
                }
                for with_id in all(&copy, "[id]") {
                    let _ = with_id.remove_attribute("id");
                }
                let _ = self.main.append_child(&copy);
                self.rooms.push(copy);
            }
        }
        for room in &self.rooms {
            let _ = room.class_list().remove_2("near", "current");
        }
        self.here = -1;
    }

    fn measure(&mut self) {
        let w = window();
        let size =
            |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64()).unwrap_or(1.0);
        self.width = f64::from(dom::root().client_width()).max(1.0);
        self.height = size(w.inner_height()).max(1.0);
        // Room to go a little past the last door before starting over.
        let rooms = self.rooms.len() as f64 - if self.closed() { 0.0 } else { 1.0 };
        let track = (rooms + 0.12) * self.stride() + self.height;
        set(&dom::root(), "--track", &format!("{track:.0}px"));
        self.rooms.iter().for_each(fit);
    }

    fn room(&self, i: i64) -> Option<&HtmlElement> {
        let n = self.rooms.len() as i64;
        if self.closed() {
            self.rooms.get(i.rem_euclid(n.max(1)) as usize)
        } else {
            self.rooms.get(usize::try_from(i).ok()?)
        }
    }

    fn door_of(&self, i: i64) -> Similarity {
        let layout = self
            .room(i)
            .and_then(|r| r.get_attribute("data-layout")?.parse().ok())
            .unwrap_or(0);
        door(layout, self.width, self.height).map(self.width, self.height, self.mirrored)
    }

    /// The room in the door of room `i`.
    fn child(&self, i: i64) -> Option<print::Child> {
        Some(print::Child {
            room: self.room(i + 1)?.clone(),
            place: self.door_of(i).matrix(),
        })
    }

    fn frame(house: &Shared, now: f64) -> bool {
        let mut h = house.borrow_mut();
        let count = h.rooms.len() as f64;
        let mut raw = h.raw();
        if h.closed() && raw >= count + 0.08 {
            // This looks exactly like where we are.
            raw -= count;
            h.depth -= count;
            h.laps += 1;
            scroll(raw * h.stride(), false);
            if let Some(dial) = &h.dial {
                let _ = dial.class_list().add_1("looped");
            }
        }
        if !h.closed() {
            raw = raw.min(count - 1.0);
            if raw > count - 4.0 && !h.fetching {
                h.fetching = true;
                wasm_bindgen_futures::spawn_local(more(house.clone()));
            }
        }
        let target = ease_depth(raw);
        let elapsed = ((now - h.last_frame) / 1000.0).clamp(0.0, 0.05);
        h.last_frame = now;
        let gap = target - h.depth;
        let moving = gap.abs() > 0.0004;
        h.depth = if moving {
            h.depth + gap * (1.0 - (-elapsed * 13.0).exp())
        } else {
            target
        };
        h.draw();
        h.wake_or_print(moving);
        // One lap is one climb of the music. A house without an end keeps
        // getting closer to the top.
        let danger = if h.closed() {
            h.depth.rem_euclid(count) / count
        } else {
            1.0 - (-h.depth / 6.0).exp()
        };
        sound::fall(danger, h.depth.round() as i64, moving);
        moving
    }

    /// Whoever stops between two rooms is still falling. Everything alive waits
    /// until there is a floor again.
    fn wake_or_print(&self, moving: bool) {
        let root = dom::root().class_list();
        let falling = moving || (self.depth - self.depth.round()).abs() > 0.001;
        if falling == root.contains("falling") {
            return;
        }
        let here = self.here.max(0);
        if falling && let Some(room) = self.room(here) {
            // As it is at this moment, or it would jump.
            print::again(room, self.child(here));
        }
        let _ = root.toggle_with_force("falling", falling);
    }

    /// Forgets the prints, because the light or the size has changed.
    fn reprint(&self) {
        for (i, room) in self.rooms.iter().enumerate() {
            let _ = room.class_list().remove_1("shaded");
            if room.class_list().contains("near") {
                print::room(room, self.child(i as i64));
            } else {
                print::forget(room);
            }
        }
    }

    fn draw(&mut self) {
        let here = self.depth.floor() as i64;
        let nearest = self.depth.round() as i64;
        // A room fills the window exactly. Only while it turns, the one before
        // shows in the corners.
        let first = if self.depth > here as f64 {
            here - 1
        } else {
            here
        };
        for (k, element) in self.rooms.iter().enumerate() {
            let n = self.rooms.len() as i64;
            // Which of the endless copies of this room is in sight, if any.
            let i = if self.closed() {
                first + (k as i64 - first).rem_euclid(n)
            } else {
                k as i64
            };
            if !(first..=here + SIGHT).contains(&i) || (i < 0 && self.laps == 0) {
                let _ = element.class_list().remove_1("near");
                continue;
            }
            let m = place(i, self.depth, |j| self.door_of(j)).matrix();
            set(
                element,
                "transform",
                &format!(
                    "matrix({:.6},{:.6},{:.6},{:.6},{:.2},{:.2})",
                    m[0], m[1], m[2], m[3], m[4], m[5]
                ),
            );
            set(element, "z-index", &(i - here + 2).to_string());
            let far = ((i as f64 - self.depth).clamp(0.0, 4.0) * 0.17).min(0.6);
            set(element, "--far", &format!("{far:.3}"));
            let classes = element.class_list();
            let _ = classes.add_1("near");
            // The room one stands in is no print, so there the shadow is.
            let _ = classes.toggle_with_force("next", i == nearest + 1);
            // Further away, whoever lives there is only a few pixels large.
            let _ = classes.toggle_with_force("close", i <= here + 1);
            if !print::is_asked(element) {
                print::room(element, self.child(i));
            }
        }
        if nearest != self.here {
            if let Some(old) = self.room(self.here).filter(|_| self.here >= 0) {
                let _ = old.class_list().remove_1("current");
            }
            self.here = nearest;
            if let Some(room) = self.room(nearest) {
                let _ = room.class_list().add_1("current");
                if let Some(tone) = room.get_attribute("data-tone") {
                    let _ = dom::root().set_attribute("data-tone", &tone);
                }
            }
            self.show_depth(nearest);
        }
    }

    fn show_depth(&self, room: i64) {
        let Some(dial) = &self.dial else { return };
        let batches = all(&self.main, ".batch");
        let total: i64 = batches
            .first()
            .and_then(|b| b.get_attribute("data-total")?.parse().ok())
            .unwrap_or(0);
        if let Some(now) = within(dial, ".now") {
            now.set_text_content(Some(&(room.rem_euclid(total.max(0) + 1)).to_string()));
        }
        if let Some(all) = within(dial, ".all") {
            all.set_text_content(Some(&total.to_string()));
        }
    }

    fn go(&self, room: f64) {
        scroll(room.max(0.0) * self.stride(), true);
    }
}

/// Makes the title of a room smaller until its words fit between the walls.
fn fit(room: &HtmlElement) {
    let Some(inscription) = within(room, ".inscription") else {
        return;
    };
    let _ = room.class_list().remove_1("tight");
    let padding = |side: &str| {
        let style = window().get_computed_style(&inscription).ok().flatten();
        style
            .and_then(|s| s.get_property_value(side).ok())
            .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(0.0) as i32
    };
    let first = inscription.offset_top() + padding("padding-top");
    let last = inscription.offset_top() + inscription.offset_height() - padding("padding-bottom");
    let words = all(&inscription, ".inscription > *");
    let fits = || {
        words
            .iter()
            .filter(|w| w.offset_height() > 0)
            .all(|w| w.offset_top() >= first - 2 && w.offset_top() + w.offset_height() <= last + 2)
    };
    for share in [100, 90, 80, 70, 62, 54, 46, 38] {
        set(room, "--fit", &format!("{}", f64::from(share) / 100.0));
        if fits() {
            return;
        }
        // Rather fewer words than a title nobody notices.
        if share == 62 {
            let _ = room.class_list().add_1("tight");
            set(room, "--fit", "0.8");
            if fits() {
                return;
            }
        }
    }
}

async fn html(url: &str) -> Option<String> {
    let response = dom::fetch(url, &RequestInit::new())
        .await
        .filter(|r| r.ok())?;
    dom::body(&response).await
}

/// Builds the next rooms onto the house.
async fn more(house: Shared) {
    let Some(url) = house.borrow().next.clone() else {
        return;
    };
    let markup = html(&url).await;
    if markup.is_none() {
        // Try again, but not on every frame.
        dom::sleep(3000).await;
    }
    let mut h = house.borrow_mut();
    // A search can have replaced the rooms in the meantime.
    if let Some(markup) = markup.filter(|_| h.next.as_ref() == Some(&url)) {
        let _ = h.main.insert_adjacent_html("beforeend", &markup);
        h.collect();
        h.measure();
        h.draw();
    }
    h.fetching = false;
}

/// A click on a door goes through it. Only the room one stands in has links.
fn doors(house: &Shared) {
    let main = house.borrow().main.clone();
    let (focus_main, focus_house) = (main.clone(), house.clone());
    let house = house.clone();
    on(&main, "click", move |event: MouseEvent| {
        let Some(room) = dom::closest(&event, ".room") else {
            return;
        };
        if room.class_list().contains("current") {
            return;
        }
        event.prevent_default();
        let h = house.borrow();
        h.go((h.depth + 0.01).floor() + 1.0);
    });

    // Moving the focus into a room brings the room.
    on(&focus_main, "focusin", move |event: Event| {
        let Some(room) = dom::closest(&event, ".room") else {
            return;
        };
        let h = focus_house.borrow();
        let Some(k) = h.rooms.iter().position(|r| *r == room) else {
            return;
        };
        let here = h.depth.round();
        if k as f64 != here.rem_euclid(h.rooms.len() as f64) {
            // The browser scrolls to what has the focus, and rooms do not scroll.
            room.set_scroll_top(0);
            h.go(k as f64);
        }
    });
}

fn keys(house: &Shared) {
    let house = house.clone();
    on(&window(), "keydown", move |event: KeyboardEvent| {
        if event.ctrl_key() || event.meta_key() || event.alt_key() {
            return;
        }
        // The plan lies over the house and has its own scrolling.
        if find(":popover-open").is_some() {
            return;
        }
        let writing = dom::closest(&event, "input, textarea, select").is_some();
        let on_control = dom::closest(&event, "a, button, summary").is_some();
        let h = house.borrow();
        let here = h.raw().round();
        let to = match event.key().as_str() {
            "/" if !writing => {
                event.prevent_default();
                h.go(0.0);
                if let Some(q) = find("#q") {
                    let _ = q.focus();
                }
                return;
            }
            _ if writing => return,
            "ArrowDown" | "PageDown" | "j" => here + 1.0,
            " " if !on_control => {
                if event.shift_key() {
                    here - 1.0
                } else {
                    here + 1.0
                }
            }
            "ArrowUp" | "PageUp" | "k" => here - 1.0,
            "Home" => 0.0,
            _ => return,
        };
        event.prevent_default();
        h.go(to);
    });
}

/// Searching rearranges the rooms behind the door while one is still typing.
fn search(house: &Shared, frames: &Rc<Frames>) {
    let main = house.borrow().main.clone();
    let later = Rc::new(Later::new());
    {
        let (house, frames, later) = (house.clone(), frames.clone(), later.clone());
        on(&main, "input", move |event: Event| {
            if dom::closest(&event, "#q").is_none() {
                return;
            }
            house.borrow_mut().query.0 = value_of("#q");
            let (house, frames) = (house.clone(), frames.clone());
            later.run(220, move || {
                wasm_bindgen_futures::spawn_local(rearrange(house, frames, false));
            });
        });
    }
    {
        let (house, frames) = (house.clone(), frames.clone());
        on(&main, "submit", move |event: Event| {
            event.prevent_default();
            later.cancel();
            house.borrow_mut().query.0 = value_of("#q");
            wasm_bindgen_futures::spawn_local(rearrange(house.clone(), frames.clone(), true));
        });
    }
    let (house, frames) = (house.clone(), frames.clone());
    on(&main.clone(), "click", move |event: MouseEvent| {
        let Some(link) = dom::closest(&event, ".current a[data-tag]") else {
            return;
        };
        if event.ctrl_key() || event.meta_key() || event.shift_key() {
            return;
        }
        event.prevent_default();
        let tag = link.get_attribute("data-tag").unwrap_or_default();
        {
            let mut h = house.borrow_mut();
            let same = h.query.1 == tag;
            h.query.1 = if same { String::new() } else { tag };
        }
        wasm_bindgen_futures::spawn_local(rearrange(house.clone(), frames.clone(), false));
    });
}

async fn rearrange(house: Shared, frames: Rc<Frames>, enter: bool) {
    let query = house.borrow().query.clone();
    let mut parts = Vec::new();
    if !query.0.trim().is_empty() {
        parts.push(format!("q={}", String::from(encode(query.0.trim()))));
    }
    if !query.1.is_empty() {
        parts.push(format!("tag={}", String::from(encode(&query.1))));
    }
    let search = if parts.is_empty() {
        String::new()
    } else {
        format!("?{}", parts.join("&"))
    };
    let lang = dom::root().get_attribute("data-lang").unwrap_or_default();
    let Some(markup) = html(&format!("/{lang}/rooms{search}")).await else {
        return;
    };
    if house.borrow().query != query {
        return;
    }
    {
        let mut h = house.borrow_mut();
        for batch in all(&h.main, ".batch") {
            batch.remove();
        }
        let _ = h.main.insert_adjacent_html("beforeend", &markup);
        // Back in the vestibule, in front of the new rooms.
        h.laps = 0;
        if let Some(dial) = &h.dial {
            let _ = dial.class_list().remove_1("looped");
        }
        h.depth = h.depth.min(1.0);
        h.collect();
        h.measure();
        for link in all(&h.main, ".vestibule a[data-tag]") {
            if link.get_attribute("data-tag").as_deref() == Some(query.1.as_str()) {
                let _ = link.set_attribute("aria-current", "true");
            } else {
                let _ = link.remove_attribute("aria-current");
            }
        }
        h.draw();
        announce(&h, !search.is_empty());
    }
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("/{lang}{search}")),
        );
    }
    let top = if enter { 1.0 } else { 0.0 };
    house.borrow().go(top);
    frames.wake();
}

fn announce(h: &House, filtered: bool) {
    let Some(found) = find(".found") else { return };
    let total = find(".batch")
        .and_then(|b| b.get_attribute("data-total"))
        .unwrap_or_default();
    let key = if total == "0" {
        "data-none"
    } else {
        "data-found"
    };
    let text = found
        .get_attribute(key)
        .unwrap_or_default()
        .replace("{n}", &total);
    found.set_text_content(filtered.then_some(text.as_str()));
    if let Some(room) = h.rooms.first() {
        fit(room);
    }
    h.show_depth(h.here.max(0));
}

/// Coming back from an article leads to the room one left.
fn restore(house: Shared, frames: Rc<Frames>) {
    const KEY: &str = "depth";
    let Ok(Some(storage)) = window().session_storage() else {
        return;
    };
    let place = || {
        let l = window().location();
        l.pathname().unwrap_or_default() + &l.search().unwrap_or_default()
    };
    if let Ok(history) = window().history() {
        let _ = history.set_scroll_restoration(web_sys::ScrollRestoration::Manual);
    }
    {
        let (house, storage) = (house.clone(), storage.clone());
        on(&window(), "pagehide", move |_: Event| {
            let raw = house.borrow().raw();
            let _ = storage.set_item(KEY, &format!("{raw:.3} {}", place()));
        });
    }
    let kept = storage.get_item(KEY).ok().flatten().unwrap_or_default();
    let Some((raw, path)) = kept.split_once(' ') else {
        return;
    };
    let (Ok(raw), true) = (raw.parse::<f64>(), path == place()) else {
        return;
    };
    if raw < 0.5 {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        while !house.borrow().closed() && house.borrow().rooms.len() as f64 <= raw + 1.0 {
            let before = house.borrow().rooms.len();
            more(house.clone()).await;
            if house.borrow().rooms.len() == before {
                break;
            }
        }
        let mut h = house.borrow_mut();
        h.depth = raw.round();
        let top = raw.round() * h.stride();
        h.draw();
        drop(h);
        scroll(top, false);
        frames.wake();
    });
}

/// For visitors who prefer stillness: a plain list that grows as it is read.
fn stack(main: HtmlElement) {
    let busy = Rc::new(RefCell::new(false));
    let grow = move || {
        let Some(link) = within(&main, ".deeper") else {
            return;
        };
        let near =
            link.get_bounding_client_rect().top() < 2.0 * f64::from(dom::root().client_height());
        if !near || busy.replace(true) {
            return;
        }
        let (main, busy) = (main.clone(), busy.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let next = all(&main, ".batch")
                .last()
                .and_then(|b| b.get_attribute("data-next"));
            if let Some(url) = next
                && let Some(markup) = html(&url).await
            {
                link.remove();
                let _ = main.insert_adjacent_html("beforeend", &markup);
            }
            busy.replace(false);
        });
    };
    grow();
    on(&window(), "scroll", move |_: Event| grow());
}
