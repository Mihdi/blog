//! The plan of the house unfolds over any page. Hovering its corner is enough;
//! a click or a tap keeps it open. Without this, the corner is a plain link.

use crate::dom::{self, Later, all, find, on, root, window, within};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlElement, MouseEvent, PointerEvent, RequestInit};

pub fn start() {
    if let Some(page) = find(".whole") {
        grow(&page);
    }
    let (Some(corner), Some(plan)) = (find("a.map"), find("#plan")) else {
        return;
    };
    if !js_sys::Reflect::has(&plan, &"showPopover".into()).unwrap_or(false) {
        return;
    }
    grow(&plan);
    let _ = corner.set_attribute("aria-haspopup", "dialog");
    let kept = Rc::new(Cell::new(false));
    let later = Rc::new(Later::new());
    let mouse = |e: &PointerEvent| e.pointer_type() == "mouse";

    {
        let (plan, later) = (plan.clone(), later.clone());
        on(&corner, "pointerenter", move |e: PointerEvent| {
            if mouse(&e) {
                fill(&plan);
                let plan = plan.clone();
                // Long enough to pass by without opening it.
                later.run(160, move || show(&plan));
            }
        });
    }
    {
        let (plan, later, kept) = (plan.clone(), later.clone(), kept.clone());
        on(&corner, "click", move |e: MouseEvent| {
            if e.ctrl_key() || e.meta_key() || e.shift_key() {
                return;
            }
            e.prevent_default();
            later.cancel();
            kept.set(true);
            fill(&plan);
            show(&plan);
            let _ = plan.focus();
        });
    }
    for place in [&corner, &plan] {
        let (plan, later, kept) = (plan.clone(), later.clone(), kept.clone());
        on(place, "pointerleave", move |e: PointerEvent| {
            if mouse(&e) && !kept.get() {
                let plan = plan.clone();
                later.run(420, move || drop(plan.hide_popover()));
            }
        });
    }
    {
        let later = later.clone();
        on(&plan, "pointerenter", move |_: Event| later.cancel());
    }
    let closed = plan.clone();
    on(&plan, "toggle", move |_: Event| {
        if !closed.matches(":popover-open").unwrap_or(false) {
            kept.set(false);
        }
    });
}

fn show(plan: &HtmlElement) {
    // It throws when the plan is open already, and then all is well.
    let _ = plan.show_popover();
    let slug = root()
        .get_attribute("data-slug")
        .or_else(|| find(".room.current").and_then(|r| r.get_attribute("data-slug")));
    for room in all(plan, ".chamber") {
        if slug.is_some() && room.get_attribute("data-slug") == slug {
            let _ = room.set_attribute("aria-current", "true");
        } else {
            let _ = room.remove_attribute("aria-current");
        }
    }
}

/// Fetches the first rooms, once.
fn fill(plan: &HtmlElement) {
    let Some(url) = plan.get_attribute("data-rooms") else {
        return;
    };
    let _ = plan.remove_attribute("data-rooms");
    let plan = plan.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if !add(&plan, &url).await {
            // The next try asks again.
            let _ = plan.set_attribute("data-rooms", &url);
        } else if plan.matches(":popover-open").unwrap_or(false) {
            show(&plan);
        }
    });
}

async fn add(plan: &HtmlElement, url: &str) -> bool {
    let response = dom::fetch(url, &RequestInit::new())
        .await
        .filter(|r| r.ok());
    let (Some(response), Some(rooms)) = (response, within(plan, ".chambers")) else {
        return false;
    };
    let Some(markup) = dom::body(&response).await else {
        return false;
    };
    if let Some(more) = within(plan, ".more") {
        more.remove();
    }
    rooms.insert_adjacent_html("beforeend", &markup).is_ok()
}

/// More rooms come while one scrolls towards the last ones.
fn grow(plan: &HtmlElement) {
    let busy = Rc::new(Cell::new(false));
    let scroller: web_sys::EventTarget = if plan.id() == "plan" {
        plan.clone().unchecked_into()
    } else {
        window().unchecked_into()
    };
    let plan = plan.clone();
    on(&scroller, "scroll", move |_: Event| {
        let Some(more) = within(&plan, ".more") else {
            return;
        };
        let height = f64::from(root().client_height());
        if busy.get() || more.get_bounding_client_rect().top() > 2.0 * height {
            return;
        }
        let Some(url) = more.get_attribute("data-next") else {
            return;
        };
        busy.set(true);
        let (plan, busy) = (plan.clone(), busy.clone());
        wasm_bindgen_futures::spawn_local(async move {
            if !add(&plan, &url).await {
                dom::sleep(3000).await;
            }
            busy.set(false);
        });
    });
}
