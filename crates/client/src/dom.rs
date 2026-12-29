//! Small helpers over web-sys. The page is the server's, so a missing element
//! means "not on this page" and is never an error.

use js_sys::{Array, Function, Object, Reflect};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, Element, EventTarget, HtmlElement, RequestInit, Response, Window};

pub fn window() -> Window {
    web_sys::window().expect_throw("this runs in a window")
}

pub fn document() -> Document {
    window().document().expect_throw("a window has a document")
}

pub fn root() -> HtmlElement {
    document()
        .document_element()
        .expect_throw("a document has a root")
        .unchecked_into()
}

pub fn find(selector: &str) -> Option<HtmlElement> {
    document().query_selector(selector).ok()??.dyn_into().ok()
}

pub fn within(parent: &Element, selector: &str) -> Option<HtmlElement> {
    parent.query_selector(selector).ok()??.dyn_into().ok()
}

pub fn all(parent: &Element, selector: &str) -> Vec<HtmlElement> {
    let Ok(list) = parent.query_selector_all(selector) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.get(i)?.dyn_into().ok())
        .collect()
}

/// Listens for as long as the page lives.
pub fn on<E: JsCast + 'static>(target: &EventTarget, name: &str, f: impl FnMut(E) + 'static) {
    let mut f = f;
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        f(e.unchecked_into());
    });
    let _ = target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    closure.forget();
}

pub fn matches(query: &str) -> bool {
    window()
        .match_media(query)
        .ok()
        .flatten()
        .is_some_and(|m| m.matches())
}

pub fn still() -> bool {
    matches("(prefers-reduced-motion: reduce)")
}

/// The element the event started in, or its closest parent, that matches.
pub fn closest(event: &web_sys::Event, selector: &str) -> Option<HtmlElement> {
    let target: Element = event.target()?.dyn_into().ok()?;
    target.closest(selector).ok()??.dyn_into().ok()
}

pub fn set(element: &HtmlElement, property: &str, value: &str) {
    let _ = element.style().set_property(property, value);
}

/// A moment from 0 to 1, a transform and an opacity.
pub type Frame<'a> = (f64, &'a str, f64);

/// Plays an animation once.
pub fn animate(element: &Element, frames: &[Frame], ms: f64, delay: f64, easing: &str) {
    run(element, frames, true, ms, delay, easing);
}

/// The same, but whether the element can be seen is somebody else's business.
pub fn animate_shape(element: &Element, frames: &[Frame], ms: f64, delay: f64, easing: &str) {
    run(element, frames, false, ms, delay, easing);
}

fn run(element: &Element, frames: &[Frame], fades: bool, ms: f64, delay: f64, easing: &str) {
    let list = Array::new();
    for (offset, transform, opacity) in frames {
        let frame = object(&[
            ("offset", (*offset).into()),
            ("transform", (*transform).into()),
            // Between two frames, not over the whole.
            ("easing", easing.into()),
        ]);
        if fades {
            let _ = Reflect::set(&frame, &"opacity".into(), &(*opacity).into());
        }
        list.push(&frame);
    }
    let timing = object(&[
        ("duration", ms.into()),
        ("delay", delay.into()),
        ("fill", "backwards".into()),
    ]);
    if let Ok(animate) = Reflect::get(element, &"animate".into())
        && let Ok(animate) = animate.dyn_into::<Function>()
    {
        let _ = animate.call2(element, &list, &timing);
    }
}

fn object(entries: &[(&str, JsValue)]) -> Object {
    let object = Object::new();
    for (key, value) in entries {
        let _ = Reflect::set(&object, &(*key).into(), value);
    }
    object
}

/// Calls `f` once after `ms`, and forgets earlier calls that have not come yet.
pub struct Later {
    id: Rc<RefCell<Option<i32>>>,
}

impl Later {
    pub fn new() -> Self {
        Self { id: Rc::default() }
    }

    pub fn run(&self, ms: i32, f: impl FnOnce() + 'static) {
        self.cancel();
        let id = self.id.clone();
        let callback = Closure::once_into_js(move || {
            id.borrow_mut().take();
            f();
        });
        *self.id.borrow_mut() = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(), ms)
            .ok();
    }

    pub fn cancel(&self) {
        if let Some(id) = self.id.borrow_mut().take() {
            window().clear_timeout_with_handle(id);
        }
    }
}

pub async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = JsFuture::from(promise).await;
}

pub async fn fetch(url: &str, init: &RequestInit) -> Option<Response> {
    let promise = window().fetch_with_str_and_init(url, init);
    JsFuture::from(promise).await.ok()?.dyn_into().ok()
}

pub async fn body(response: &Response) -> Option<String> {
    JsFuture::from(response.text().ok()?)
        .await
        .ok()?
        .as_string()
}

/// Runs `f` on every frame until it answers `false`.
pub struct Frames {
    f: Rc<dyn Fn(f64) -> bool>,
    running: Rc<RefCell<bool>>,
}

impl Frames {
    pub fn new(f: impl Fn(f64) -> bool + 'static) -> Self {
        Self {
            f: Rc::new(f),
            running: Rc::default(),
        }
    }

    pub fn wake(&self) {
        if !self.running.replace(true) {
            Self::next(self.f.clone(), self.running.clone());
        }
    }

    fn next(f: Rc<dyn Fn(f64) -> bool>, running: Rc<RefCell<bool>>) {
        let callback = Closure::once_into_js(move |now: f64| {
            if f(now) {
                Self::next(f, running);
            } else {
                running.replace(false);
            }
        });
        let _ = window().request_animation_frame(callback.unchecked_ref());
    }
}
