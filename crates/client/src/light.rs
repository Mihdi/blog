//! The light switch, and the lamp that follows the pointer in the dark.

use crate::dom::{self, closest, document, find, on, root, set, window};
use js_sys::{Function, Reflect};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Event, HtmlFormElement, PointerEvent, RequestInit, UrlSearchParams};

const LIGHT: &str = "light";

pub fn start() {
    if let Some(form) = find("form.light") {
        on(&form.clone(), "submit", move |event: Event| {
            event.prevent_default();
            switch(form.unchecked_ref());
        });
    }
    // Opening one thing closes the language list.
    on(&document(), "click", |event: Event| {
        if closest(&event, ".tongues").is_none()
            && let Some(list) = find(".tongues[open]")
        {
            let _ = list.remove_attribute("open");
        }
    });
    if dom::matches("(hover: hover)")
        && !dom::still()
        && let Some(lamp) = find(".lamp")
    {
        on(&window(), "pointermove", move |event: PointerEvent| {
            let _ = root().class_list().add_1("lit");
            set(
                &lamp,
                "transform",
                &format!("translate({}px,{}px)", event.client_x(), event.client_y()),
            );
        });
    }
}

pub fn is_dark() -> bool {
    match root().get_attribute("data-theme").as_deref() {
        Some("dark") => true,
        Some("light") => false,
        _ => dom::matches("(prefers-color-scheme: dark)"),
    }
}

/// Calls `f` after the light has changed, here or in the whole system.
pub fn changed(f: impl Fn() + 'static) {
    let f = std::rc::Rc::new(f);
    let again = f.clone();
    on(&window(), LIGHT, move |_: Event| again());
    if let Ok(Some(system)) = window().match_media("(prefers-color-scheme: dark)") {
        on(&system, "change", move |_: Event| f());
    }
}

fn switch(form: &HtmlFormElement) {
    let to = if is_dark() { "light" } else { "dark" };
    let flip = move || {
        let _ = root().set_attribute("data-theme", to);
        if let Ok(event) = Event::new(LIGHT) {
            let _ = window().dispatch_event(&event);
        }
    };

    // The new light spreads from the switch, where the browser can do that.
    let page = document();
    let begin = Reflect::get(&page, &"startViewTransition".into())
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok())
        .filter(|_| !dom::still());
    if let Some(begin) = begin {
        let at = form.get_bounding_client_rect();
        let html = root();
        set(
            &html,
            "--lx",
            &format!("{}px", at.left() + at.width() / 2.0),
        );
        set(
            &html,
            "--ly",
            &format!("{}px", at.top() + at.height() / 2.0),
        );
        let _ = html.class_list().add_1("dawning");
        if let Ok(transition) = begin.call1(&page, &Closure::once_into_js(flip)) {
            let done = Closure::once_into_js(|| {
                let _ = root().class_list().remove_1("dawning");
            });
            if let Ok(finished) = Reflect::get(&transition, &"finished".into()) {
                let finished: js_sys::Promise = finished.unchecked_into();
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(finished).await;
                    let _ = done.unchecked_ref::<Function>().call0(&JsValue::NULL);
                });
            }
        }
    } else {
        flip();
    }

    // The server remembers, so the next page is drawn right the first time.
    let Ok(body) = UrlSearchParams::new() else {
        return;
    };
    body.set("to", to);
    body.set("back", "/robots.txt");
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&body);
    wasm_bindgen_futures::spawn_local(async move {
        let _ = dom::fetch("/light", &init).await;
    });
}
