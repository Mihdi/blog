//! Prints of the murals. A drawing made of lines has to be drawn again
//! whenever its size changes, which in a fall is always. A picture of it only
//! has to be moved. Whoever lives in a drawing is not in its print.

use crate::dom::{document, window, within};
use wasm_bindgen::{JsCast, JsValue};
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

/// The room that hangs in the door of another one, and how it lies there, as
/// the six numbers of a CSS `matrix()`.
pub struct Child {
    pub room: HtmlElement,
    pub place: [f64; 6],
}

/// Prints the mural of a room as it looks now. The room gets the class
/// `printed` once that is done, and until then shows the original.
///
/// The shadow of the next room never moves on this wall, so it becomes part of
/// the print, and the next room gets the class `shaded`. Photographs breathe,
/// and a shadow must not, so on those it stays what it was. So it does where it
/// reaches past the mural, or the print would cut it off.
pub fn room(room: &HtmlElement, child: Option<Child>) {
    let Some(wall) = within(room, ".mural") else {
        return;
    };
    let child = child
        .filter(|c| within(&wall, ".mural-photo").is_none() && has_space(room, &wall, c.place));
    if let Some(child) = &child {
        let _ = child.room.class_list().remove_1("shaded");
    }
    let _ = room.class_list().add_1("asked");
    let _ = room.class_list().remove_1("printed");
    let room = room.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if print(&room, &wall, child.as_ref()).await.is_some() {
            let _ = room.class_list().add_1("printed");
            if let Some(child) = &child {
                let _ = child.room.class_list().add_1("shaded");
            }
        }
    });
}

/// Prints a drawing again, because some of its lines have moved on.
pub fn again(one: &HtmlElement, child: Option<Child>) {
    if within(one, ".mural-art").is_some() {
        room(one, child);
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

async fn print(room: &HtmlElement, wall: &HtmlElement, child: Option<&Child>) -> Option<()> {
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

    let shadow = HtmlImageElement::new().ok()?;
    if child.is_some() {
        shadow.set_src("/assets/img/shadow.png");
        JsFuture::from(shadow.decode()).await.ok()?;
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
    if let Some(child) = child {
        shade(&paper, &shadow, room, wall, child.place, sharp).ok()?;
    }
    if canvas.parent_element().is_none() {
        let original = wall.first_element_child()?;
        original.insert_adjacent_element("afterend", &canvas).ok()?;
    }
    Some(())
}

fn size(one: &HtmlElement) -> (f64, f64) {
    (
        f64::from(one.offset_width()),
        f64::from(one.offset_height()),
    )
}

fn rem() -> f64 {
    let style = window().get_computed_style(&crate::dom::root());
    style
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("font-size").ok())
        .and_then(|v| v.trim_end_matches("px").parse().ok())
        .unwrap_or(16.0)
}

/// Whether the shadow of the next room lies on the mural as far as anybody can
/// see it. Its last 1.6rem are too faint.
fn has_space(room: &HtmlElement, wall: &HtmlElement, m: [f64; 6]) -> bool {
    let ((w, h), (wide, high), reach) = (size(room), size(wall), 7.3 * rem());
    let (x, y) = (w / 2.0 + reach, h / 2.0 + reach);
    // Doors only turn by right angles, so one corner says it all.
    let (x, y) = (
        m[0].abs() * x + m[2].abs() * y,
        m[1].abs() * x + m[3].abs() * y,
    );
    let (left, top) = (f64::from(wall.offset_left()), f64::from(wall.offset_top()));
    let (cx, cy) = (w / 2.0 + m[4] - left, h / 2.0 + m[5] - top);
    cx >= x && cy >= y && cx + x <= wide && cy + y <= high
}

/// Draws the shadow around the next room, like the `border-image` in `rooms.css`.
fn shade(
    paper: &CanvasRenderingContext2d,
    shadow: &HtmlImageElement,
    room: &HtmlElement,
    wall: &HtmlElement,
    m: [f64; 6],
    sharp: f64,
) -> Result<(), JsValue> {
    let (rem, (w, h)) = (rem(), size(room));
    paper.set_transform(sharp, 0.0, 0.0, sharp, 0.0, 0.0)?;
    paper.translate(
        w / 2.0 - f64::from(wall.offset_left()),
        h / 2.0 - f64::from(wall.offset_top()),
    )?;
    paper.transform(m[0], m[1], m[2], m[3], m[4], m[5])?;
    paper.translate(-w / 2.0, -h / 2.0)?;
    let (out, edge) = (8.9 * rem, 8.0 * rem);
    // Where each of the three stripes starts and how wide it is, in the file
    // and on the wall.
    let file = [(0.0, 64.0), (64.0, 2.0), (66.0, 64.0)];
    let stripes = |size: f64| {
        [
            (-out, edge),
            (edge - out, size + 2.0 * (out - edge)),
            (size + out - edge, edge),
        ]
    };
    for (row, (y, high)) in stripes(h).into_iter().enumerate() {
        for (column, (x, wide)) in stripes(w).into_iter().enumerate() {
            if (row, column) == (1, 1) {
                continue;
            }
            let ((fx, fw), (fy, fh)) = (file[column], file[row]);
            paper.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                shadow, fx, fy, fw, fh, x, y, wide, high,
            )?;
        }
    }
    Ok(())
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
