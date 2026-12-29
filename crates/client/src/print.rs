//! Prints of the murals. A drawing made of lines has to be drawn again
//! whenever its size changes, which in a fall is always. A picture of it only
//! has to be moved. Whoever lives in a drawing is not in its print.

use crate::dom::{document, window, within};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, HtmlImageElement,
    XmlSerializer,
};

/// More pixels than this are not worth their memory.
const LARGEST: f64 = 3_000_000.0;
/// What the style sheets decide about a drawing, and a file would not know.
const STYLES: [&str; 8] = [
    "fill",
    "stroke",
    "stroke-width",
    "opacity",
    "transform",
    "paint-order",
    "shape-rendering",
    "stroke-linejoin",
];

/// Prints the mural of a room as it looks now. The room gets the class
/// `printed` once that is done, and until then shows the original.
pub fn room(room: &HtmlElement) {
    let Some(wall) = within(room, ".mural") else {
        return;
    };
    let _ = room.class_list().add_1("asked");
    let _ = room.class_list().remove_1("printed");
    let room = room.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if print(&room, &wall).await.is_some() {
            let _ = room.class_list().add_1("printed");
        }
    });
}

/// Prints a drawing again, because some of its lines have moved on.
pub fn again(one: &HtmlElement) {
    if within(one, ".mural-art").is_some() {
        room(one);
    }
}

/// Takes the print away, for a room that will need another one.
pub fn forget(room: &HtmlElement) {
    let _ = room.class_list().remove_2("asked", "printed");
}

/// Whether this room has a print or will have one soon.
pub fn is_asked(room: &HtmlElement) -> bool {
    room.class_list().contains("asked")
}

async fn print(room: &HtmlElement, wall: &HtmlElement) -> Option<()> {
    let (w, h) = (
        f64::from(wall.offset_width()),
        f64::from(wall.offset_height()),
    );
    if w < 1.0 || h < 1.0 {
        return None;
    }
    let sharp = window()
        .device_pixel_ratio()
        .min((LARGEST / (w * h)).sqrt())
        .max(0.5);
    let (w, h) = ((w * sharp).round(), (h * sharp).round());

    let photo = within(wall, ".mural-photo").and_then(|p| p.dyn_into::<HtmlImageElement>().ok());
    let picture = match &photo {
        Some(photo) => photo.clone(),
        None => drawing(&wall.query_selector(".mural-art").ok()??, w, h)?,
    };
    if photo.is_none() {
        JsFuture::from(picture.decode()).await.ok()?;
    } else if !picture.complete() || picture.natural_width() == 0 {
        // Photographs load when they come near, and decode() gives up on those.
        let loaded = js_sys::Promise::new(&mut |done, failed| {
            picture.set_onload(Some(&done));
            picture.set_onerror(Some(&failed));
        });
        JsFuture::from(loaded).await.ok()?;
    }

    let canvas = match within(wall, ".print") {
        Some(old) => old.dyn_into::<HtmlCanvasElement>().ok()?,
        None => {
            let new: HtmlCanvasElement =
                document().create_element("canvas").ok()?.dyn_into().ok()?;
            new.set_class_name("print");
            new
        }
    };
    canvas.set_width(w as u32);
    canvas.set_height(h as u32);
    let paper: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    if photo.is_some() {
        // Its light on grey is the photograph without its colours, also in
        // browsers that have no filters here.
        paper.set_fill_style_str("#808080");
        paper.fill_rect(0.0, 0.0, w, h);
        paper.set_filter("grayscale(1) contrast(1.15)");
        paper.set_global_composite_operation("luminosity").ok()?;
        let (pw, ph) = (
            f64::from(picture.natural_width()),
            f64::from(picture.natural_height()),
        );
        let scale = (w / pw).max(h / ph);
        let (pw, ph) = (pw * scale, ph * scale);
        paper
            .draw_image_with_html_image_element_and_dw_and_dh(
                &picture,
                (w - pw) / 2.0,
                (h - ph) / 2.0,
                pw,
                ph,
            )
            .ok()?;
        // And a little of the wall on top.
        let wall_paper = window()
            .get_computed_style_with_pseudo_elt(room, "::before")
            .ok()??;
        paper.set_filter("none");
        paper.set_global_composite_operation("source-over").ok()?;
        paper.set_global_alpha(0.2);
        paper.set_fill_style_str(&wall_paper.get_property_value("background-color").ok()?);
        paper.fill_rect(0.0, 0.0, w, h);
    } else {
        paper
            .draw_image_with_html_image_element_and_dw_and_dh(&picture, 0.0, 0.0, w, h)
            .ok()?;
    }
    if canvas.parent_element().is_none() {
        let original = wall.first_element_child()?;
        original.insert_adjacent_element("afterend", &canvas).ok()?;
    }
    Some(())
}

/// The drawing as a file of its own.
fn drawing(art: &Element, w: f64, h: f64) -> Option<HtmlImageElement> {
    let copy: Element = art.clone_node_with_deep(true).ok()?.dyn_into().ok()?;
    let (from, to) = (
        art.query_selector_all("*").ok()?,
        copy.query_selector_all("*").ok()?,
    );
    for i in 0..from.length() {
        let (from, to): (Element, Element) =
            (from.get(i)?.dyn_into().ok()?, to.get(i)?.dyn_into().ok()?);
        if from.class_list().contains("hit") {
            continue;
        }
        let now = window().get_computed_style(&from).ok()??;
        let style: String = STYLES
            .iter()
            .filter_map(|name| {
                let value = now.get_property_value(name).ok()?;
                (!value.is_empty() && (value != "none" || matches!(*name, "fill" | "stroke")))
                    .then(|| format!("{name}:{value};"))
            })
            .collect();
        to.set_attribute("style", &style).ok()?;
    }
    // They stand in front of the print and are still alive.
    let alive = copy.query_selector_all(".life, .critter, .glow").ok()?;
    for one in (0..alive.length()).filter_map(|i| alive.get(i)?.dyn_into::<Element>().ok()) {
        one.remove();
    }
    let ink = window().get_computed_style(art).ok()??;
    let ink = ink.get_property_value("color").ok()?;
    copy.set_attribute("style", &format!("color:{ink}")).ok()?;
    copy.set_attribute("xmlns", "http://www.w3.org/2000/svg")
        .ok()?;
    copy.set_attribute("width", &w.to_string()).ok()?;
    copy.set_attribute("height", &h.to_string()).ok()?;
    let file = XmlSerializer::new().ok()?.serialize_to_string(&copy).ok()?;
    let image = HtmlImageElement::new().ok()?;
    image.set_src(&format!(
        "data:image/svg+xml,{}",
        String::from(js_sys::encode_uri_component(&file))
    ));
    Some(image)
}
