//! The contact form: the letter turns, vanishes in the circle, and is sent.

use crate::dom::{self, all, document, find, on, within};
use wasm_bindgen::JsCast;
use web_sys::{Event, FormData, HtmlElement, HtmlFormElement, RequestInit, UrlSearchParams};

pub fn start() {
    let Some(form) = find("form.letter") else {
        return;
    };
    on(&form.clone(), "submit", move |event: Event| {
        event.prevent_default();
        wasm_bindgen_futures::spawn_local(send(form.clone().unchecked_into()));
    });
}

async fn send(form: HtmlFormElement) {
    let button = within(&form, "button");
    // A second click must not send a second letter.
    if button.as_ref().is_some_and(|b| b.has_attribute("disabled")) {
        return;
    }
    let disable = |on: bool| {
        if let Some(b) = &button {
            let _ = b.toggle_attribute_with_force("disabled", on);
        }
    };
    disable(true);
    let outcome = post(&form).await.unwrap_or_else(|| "failed".into());
    if outcome == "sent" && !dom::still() {
        let _ = form.class_list().add_1("leaving");
        dom::sleep(1500).await;
        let _ = form.class_list().remove_1("leaving");
    }
    for p in all(
        &document()
            .document_element()
            .unwrap_or_else(|| form.clone().into()),
        ".answer p",
    ) {
        p.set_hidden(p.get_attribute("data-outcome").as_deref() != Some(outcome.as_str()));
    }
    disable(false);
    let next: Option<HtmlElement> = match outcome.as_str() {
        "sent" => {
            form.reset();
            find(".answer")
        }
        "bad_name" => find("#name"),
        "bad_email" => find("#email"),
        "bad_message" => find("#message"),
        _ => None,
    };
    if let Some(next) = next {
        let _ = next.focus();
    }
}

/// Posts the form as a browser would, and reads the outcome off the page that
/// comes back.
async fn post(form: &HtmlFormElement) -> Option<String> {
    let data = FormData::new_with_form(form).ok()?;
    let body = UrlSearchParams::new_with_record_from_str_to_str(
        js_sys::Object::from_entries(&data).ok()?.unchecked_ref(),
    )
    .ok()?;
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&body);
    let response = dom::fetch(&form.action(), &init).await?;
    let page = document().create_element("template").ok()?;
    page.set_inner_html(&dom::body(&response).await?);
    let content = page
        .dyn_into::<web_sys::HtmlTemplateElement>()
        .ok()?
        .content();
    let shown = content.query_selector(".answer p:not([hidden])").ok()??;
    shown.get_attribute("data-outcome")
}
