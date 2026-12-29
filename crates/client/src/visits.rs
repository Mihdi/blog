//! Counts visits: which page, how far, how long. No cookie and no identity.
//! Browsers that ask not to be tracked are not counted at all.

use crate::dom::{document, find, on, root, window};
use js_sys::Reflect;
use std::{cell::Cell, rc::Rc};
use web_sys::Event;

pub fn start() {
    let page = root().get_attribute("data-place").unwrap_or_default();
    let counted = matches!(
        page.as_str(),
        "home" | "plan" | "article" | "about" | "contact"
    );
    let refuses = |name: &str| {
        Reflect::get(&window().navigator(), &name.into())
            .is_ok_and(|v| v.as_bool() == Some(true) || v.as_string().as_deref() == Some("1"))
    };
    // A draft has no slug, because only its author sees it.
    let unseen = page == "article" && root().get_attribute("data-slug").is_none();
    if !counted || unseen || refuses("globalPrivacyControl") || refuses("doNotTrack") {
        return;
    }
    let prerendering =
        Reflect::get(&document(), &"prerendering".into()).is_ok_and(|v| v.is_truthy());
    if prerendering {
        // Drawn ahead of time: it only counts if somebody comes.
        on(&document(), "prerenderingchange", move |_: Event| {
            count(page.clone())
        });
    } else {
        count(page);
    }
}

fn count(page: String) {
    send("view", &page, 0, 0);
    if page != "article" {
        return;
    }
    let now = || window().performance().map_or(0.0, |p| p.now());
    let since = Rc::new(Cell::new(now()));
    let seconds = Rc::new(Cell::new(0.0));
    let depth = Rc::new(Cell::new(0.0f64));
    {
        let depth = depth.clone();
        on(&window(), "scroll", move |_: Event| {
            let Some(text) = find(".corridor") else {
                return;
            };
            let r = text.get_bounding_client_rect();
            let seen = f64::from(root().client_height()) - r.top();
            depth.set(depth.get().max(100.0 * seen / r.height().max(1.0)));
        });
    }
    // `visibilitychange` is the last event every browser promises to send.
    let sent = Cell::new(false);
    on(&document(), "visibilitychange", move |_: Event| {
        if document().hidden() {
            seconds.set(seconds.get() + (now() - since.get()) / 1000.0);
            if !sent.replace(true) {
                send(
                    "read",
                    "article",
                    depth.get().clamp(0.0, 100.0) as u32,
                    seconds.get() as u32,
                );
            }
        } else {
            since.set(now());
        }
    });
}

fn send(kind: &str, page: &str, depth: u32, seconds: u32) {
    let quote = |s: &str| String::from(js_sys::JSON::stringify(&s.into()).unwrap_or_default());
    let slug = root()
        .get_attribute("data-slug")
        .map_or("null".into(), |s| quote(&s));
    let lang = root().get_attribute("data-lang").unwrap_or_default();
    let from = web_sys::Url::new(&document().referrer())
        .map(|u| u.hostname())
        .unwrap_or_default();
    let here = window().location().hostname().unwrap_or_default();
    let from = if from.is_empty() || from == here {
        "null".into()
    } else {
        quote(&from)
    };
    let width = root().client_width();
    let body = format!(
        "{{\"kind\":\"{kind}\",\"page\":\"{page}\",\"slug\":{slug},\"lang\":\"{lang}\",\
         \"referrer\":{from},\"width\":{width},\"depth\":{depth},\"seconds\":{seconds}}}"
    );
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_body(&body.into());
    // Lets the request outlive the page.
    let _ = Reflect::set(&init, &"keepalive".into(), &true.into());
    if let Ok(headers) = web_sys::Headers::new() {
        let _ = headers.set("content-type", "application/json");
        init.set_headers(&headers);
    }
    // Sent right now: a page that is leaving does not wait for a task.
    let _ = window().fetch_with_str_and_init("/events", &init);
}
