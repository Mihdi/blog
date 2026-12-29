//! The article page.

use crate::dom::{self, Later, all, closest, document, find, on, root, window, within};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlElement, MouseEvent};

pub fn start() {
    let Some(corridor) = find(".corridor") else {
        return;
    };

    // Past the threshold, the walls take the colours of the page.
    let threshold = find(".threshold");
    let exit = find(".exit");
    let look = move || {
        let half = f64::from(root().client_height()) * 0.5;
        let inside = corridor.get_bounding_client_rect().top() < half
            && exit
                .as_ref()
                .is_none_or(|e| e.get_bounding_client_rect().bottom() > 1.2 * half);
        let _ = root()
            .class_list()
            .toggle_with_force("reading", inside && threshold.is_some());
    };
    look();
    on(&window(), "scroll", move |_: Event| look());

    copying();
    notes();
}

fn copying() {
    if !js_sys::Reflect::has(&window().navigator(), &"clipboard".into()).unwrap_or(false) {
        return;
    }
    for button in all(&root(), "button.copy") {
        button.set_hidden(false);
        let later = Rc::new(Later::new());
        let label = button.text_content();
        let b = button.clone();
        on(&button, "click", move |_: Event| {
            let code = b
                .parent_element()
                .and_then(|f| within(&f, "pre"))
                .and_then(|p| p.text_content());
            let _ = window()
                .navigator()
                .clipboard()
                .write_text(&code.unwrap_or_default());
            b.set_text_content(b.get_attribute("data-done").as_deref());
            let (b, label) = (b.clone(), label.clone());
            later.run(1600, move || b.set_text_content(label.as_deref()));
        });
    }
}

/// On wide windows a note's number points to the margin instead of the end.
fn notes() {
    let margin = |link: &HtmlElement| {
        let n = link.text_content()?;
        all(&root(), ".margin").into_iter().find(|note| {
            within(note, ".margin-n")
                .and_then(|s| s.text_content())
                .as_deref()
                == Some(n.as_str())
                && note.offset_height() > 0
        })
    };
    let call = move |event: &MouseEvent, on: bool| {
        let link = closest(event, ".ref a")?;
        let note = margin(&link)?;
        note.class_list().toggle_with_force("called", on).ok()?;
        Some(note)
    };
    let page = document();
    on(&page, "mouseover", move |e: MouseEvent| {
        drop(call(&e, true))
    });
    on(&page, "mouseout", move |e: MouseEvent| {
        drop(call(&e, false))
    });
    on(&page, "click", move |e: MouseEvent| {
        if let Some(note) = call(&e, true) {
            e.prevent_default();
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Nearest);
            if !dom::still() {
                options.set_behavior(web_sys::ScrollBehavior::Smooth);
            }
            note.unchecked_ref::<web_sys::Element>()
                .scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
}
