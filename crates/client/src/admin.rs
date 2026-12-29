//! The admin pages: dropping tarballs, and texts that save themselves.

use crate::dom::{self, Later, all, closest, find, on, root, set, window, within};
use std::rc::Rc;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{
    DragEvent, Element, Event, File, HtmlElement, HtmlFormElement, HtmlInputElement,
    HtmlProgressElement, HtmlTextAreaElement, ProgressEvent, RequestInit, UrlSearchParams,
    XmlHttpRequest,
};

pub fn start() {
    let Some(workshop) = find(".workshop") else {
        return;
    };
    for form in all(&workshop, "form[data-upload]") {
        uploads(form.unchecked_into());
    }
    // A file dropped beside the door must not replace the page.
    on(&window(), "dragover", |e: DragEvent| e.prevent_default());
    on(&window(), "drop", |e: DragEvent| e.prevent_default());
    if workshop.class_list().contains("texts") {
        texts(workshop);
    }
}

fn uploads(form: HtmlFormElement) {
    let Some(gate) = within(&form, ".gate") else {
        return;
    };
    for (name, over) in [
        ("dragenter", true),
        ("dragover", true),
        ("dragleave", false),
    ] {
        let g = gate.clone();
        on(&gate, name, move |e: DragEvent| {
            e.prevent_default();
            let _ = g.class_list().toggle_with_force("over", over);
        });
    }
    {
        let (g, form) = (gate.clone(), form.clone());
        on(&gate, "drop", move |e: DragEvent| {
            e.prevent_default();
            e.stop_propagation();
            let _ = g.class_list().remove_1("over");
            if let Some(file) = e
                .data_transfer()
                .and_then(|d| d.files())
                .and_then(|f| f.get(0))
            {
                upload(&form, &file);
            }
        });
    }
    let input = within(&form, "input[type=file]");
    if let Some(input) = input.and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) {
        on(&input.clone(), "change", move |_: Event| {
            if let Some(file) = input.files().and_then(|f| f.get(0)) {
                upload(&form, &file);
            }
            input.set_value("");
        });
    }
}

/// `fetch` cannot tell how far an upload is, so this is the older way.
fn upload(form: &HtmlFormElement, file: &File) {
    let bar = within(form, "progress").and_then(|p| p.dyn_into::<HtmlProgressElement>().ok());
    let busy = within(form, ".busy");
    let (Some(bar), Some(busy)) = (bar, busy) else {
        return;
    };
    if !bar.hidden() || !busy.hidden() {
        return;
    }
    let report = form
        .closest(".spine, .drop")
        .ok()
        .flatten()
        .and_then(|place| within(&place, ".report"));
    let Ok(request) = XmlHttpRequest::new() else {
        return;
    };
    if request.open("POST", &form.action()).is_err() {
        return;
    }
    let _ = request.set_request_header("content-type", "application/octet-stream");
    let _ = request.set_request_header("accept", "application/json");
    bar.set_value(0.0);
    bar.set_hidden(false);
    if let Ok(up) = request.upload() {
        let (bar, busy) = (bar.clone(), busy.clone());
        on(&up, "progress", move |e: ProgressEvent| {
            let done = if e.total() > 0.0 {
                100.0 * e.loaded() / e.total()
            } else {
                0.0
            };
            bar.set_value(done);
            let all_sent = done >= 100.0;
            bar.set_hidden(all_sent);
            busy.set_hidden(!all_sent);
        });
    }
    let answer = request.clone();
    on(&request, "loadend", move |_: Event| {
        bar.set_hidden(true);
        busy.set_hidden(true);
        let status = answer.status().unwrap_or(0);
        if status == 401 {
            let _ = window().location().set_href("/login");
            return;
        }
        let Some(report) = &report else { return };
        let text = answer.response_text().ok().flatten().unwrap_or_default();
        // The server wrote this and escaped what came from the tarball.
        report.set_inner_html(&text);
        if status == 200 {
            wasm_bindgen_futures::spawn_local(refresh());
        }
    });
    let _ = request.send_with_opt_blob(Some(file));
}

/// Redraws the list of articles, and keeps the report that is being read.
async fn refresh() {
    let Some(response) = dom::fetch("/admin", &RequestInit::new())
        .await
        .filter(|r| r.ok())
    else {
        return;
    };
    let Some(text) = dom::body(&response).await else {
        return;
    };
    let Ok(parsed) = web_sys::window()
        .and_then(|w| w.document())
        .ok_or(JsValue::NULL)
        .and_then(|d| d.create_element("template"))
    else {
        return;
    };
    parsed.set_inner_html(&text);
    let template: web_sys::HtmlTemplateElement = parsed.unchecked_into();
    let fresh: Option<Element> = template.content().query_selector(".shelf").ok().flatten();
    let (Some(fresh), Some(old)) = (fresh, find(".shelf")) else {
        return;
    };
    let kept: Vec<(String, String)> = all(&old, ".spine")
        .iter()
        .filter_map(|s| {
            let link = within(s, "h2 a")?.get_attribute("href")?;
            let report = within(s, ".report")?.inner_html();
            (!report.is_empty()).then_some((link, report))
        })
        .collect();
    let _ = old.replace_with_with_node_1(&fresh);
    for spine in all(&fresh, ".spine") {
        let link = within(&spine, "h2 a")
            .and_then(|a| a.get_attribute("href"))
            .unwrap_or_default();
        if let (Some((_, html)), Some(report)) = (
            kept.iter().find(|(l, _)| *l == link),
            within(&spine, ".report"),
        ) {
            report.set_inner_html(html);
        }
    }
    for form in all(&fresh, "form[data-upload]") {
        uploads(form.unchecked_into());
    }
}

fn texts(page: HtmlElement) {
    let Some(finder) = within(&page, ".finder") else {
        return;
    };
    finder.set_hidden(false);

    let status = within(&page, ".saved");
    let fading = Rc::new(Later::new());
    for box_ in all(&page, ".version") {
        let Some(area) = within(&box_, "textarea") else {
            continue;
        };
        let area: HtmlTextAreaElement = area.unchecked_into();
        let reset = within(&box_, ".reset");
        let default = area.get_attribute("data-default").unwrap_or_default();
        let mark = {
            let (area, reset, box_) = (area.clone(), reset.clone(), box_.clone());
            move || {
                let custom = area.value().trim() != default.trim();
                let _ = box_.toggle_attribute_with_force("data-custom", custom);
                if let Some(r) = &reset {
                    r.set_hidden(!custom);
                }
            }
        };
        mark();
        let saved = Rc::new(std::cell::RefCell::new(area.value()));
        let save = {
            let (area, status, fading) = (area.clone(), status.clone(), fading.clone());
            let mark = mark.clone();
            move || {
                let value = area.value();
                if *saved.borrow() == value {
                    return;
                }
                let (area, status, fading) = (area.clone(), status.clone(), fading.clone());
                let (saved, mark) = (saved.clone(), mark.clone());
                wasm_bindgen_futures::spawn_local(async move {
                    let ok = store(&area.name(), &value).await;
                    if ok {
                        if value.trim().is_empty() {
                            area.set_value(&area.get_attribute("data-default").unwrap_or_default());
                        }
                        *saved.borrow_mut() = area.value();
                        mark();
                    }
                    let Some(status) = status else { return };
                    let key = if ok { "data-saved" } else { "data-failed" };
                    status.set_text_content(status.get_attribute(key).as_deref());
                    let _ = status.class_list().toggle_with_force("bad", !ok);
                    if ok {
                        fading.run(2500, move || status.set_text_content(None));
                    }
                });
            }
        };
        let typing = Rc::new(Later::new());
        {
            let (save, mark, typing) = (save.clone(), mark.clone(), typing.clone());
            on(&area, "input", move |_: Event| {
                mark();
                let save = save.clone();
                typing.run(900, save);
            });
        }
        {
            let save = save.clone();
            on(&area, "change", move |_: Event| {
                typing.cancel();
                save();
            });
        }
        if let Some(reset) = reset {
            let area = area.clone();
            on(&reset, "click", move |_: Event| {
                area.set_value(&area.get_attribute("data-default").unwrap_or_default());
                mark();
                save();
                let _ = area.focus();
            });
        }
    }

    // Finding a text by its name or by what it says.
    let p = page.clone();
    on(&finder, "input", move |event: Event| {
        if let Some(find) = closest(&event, ".find") {
            let wanted = find
                .unchecked_into::<HtmlInputElement>()
                .value()
                .to_lowercase();
            for group in all(&p, ".group") {
                let mut any = false;
                for text in all(&group, ".text") {
                    let hit = wanted.is_empty()
                        || text
                            .text_content()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&wanted)
                        || all(&text, "textarea").into_iter().any(|a| {
                            let a: HtmlTextAreaElement = a.unchecked_into();
                            a.value().to_lowercase().contains(&wanted)
                        });
                    text.set_hidden(!hit);
                    any |= hit;
                }
                group.set_hidden(!any);
                if !wanted.is_empty() {
                    let _ = group.toggle_attribute_with_force("open", any);
                }
            }
        }
        if let Some(column) = closest(&event, ".columns input") {
            let column: HtmlInputElement = column.unchecked_into();
            let shown = if column.checked() { "" } else { "none" };
            for v in all(&p, &format!(".version[data-lang=\"{}\"]", column.value())) {
                set(&v, "display", shown);
            }
        }
    });
    let _ = root().class_list().add_1("js");
}

async fn store(name: &str, value: &str) -> bool {
    let Ok(body) = UrlSearchParams::new() else {
        return false;
    };
    body.set(name, value);
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&body);
    let Ok(headers) = web_sys::Headers::new() else {
        return false;
    };
    let _ = headers.set("accept", "application/json");
    init.set_headers(&headers);
    let response = dom::fetch("/admin/texts", &init).await;
    if response.as_ref().is_some_and(|r| r.status() == 401) {
        let _ = window().location().set_href("/login");
    }
    response.is_some_and(|r| r.ok())
}
