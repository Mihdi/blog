//! The last sentence about Endymion is written in blood and dries. The real
//! sentence stays in its place, and a copy that nobody reads aloud bleeds over
//! it, so without this the sentence is simply there.

use crate::dom::{self, all, document, on, root, set, window};
use std::cell::Cell;
use web_sys::{Event, HtmlElement};

/// The pen needs this long for a letter, and lifts this long between words.
const LETTER: f64 = 0.015;
const LIFT: f64 = 0.02;
/// Letters with ink at the bottom of their middle, where a drop can hang.
const FEET: &str = "iltoeéudsc";

pub fn start() {
    if dom::still() {
        return;
    }
    let Some(part) = all(&root(), ".endymion .part").pop() else {
        return;
    };
    let Some(words) = dom::within(&part, ".words") else {
        return;
    };
    let Some(sentence) = dom::within(&words, "p") else {
        return;
    };
    let Some((blood, end)) = copy(&sentence.text_content().unwrap_or_default()) else {
        return;
    };
    if words.append_child(&blood).is_err() {
        return;
    }
    set(&part, "--end", &format!("{end:.2}s"));
    let _ = part.class_list().add_1("bleeds");

    let written = Cell::new(false);
    let look = move || {
        let high = f64::from(root().client_height());
        let top = words.get_bounding_client_rect().top();
        // It is written again for whoever goes back up and returns.
        let now = if written.get() {
            top < high
        } else {
            top < high * 0.72
        };
        if now != written.replace(now) {
            let _ = part.class_list().toggle_with_force("written", now);
        }
    };
    look();
    on(&window(), "scroll", move |_: Event| look());
}

/// The sentence in words that appear one after the other, some of them with a
/// letter that drips, and when the last one is done.
fn copy(text: &str) -> Option<(HtmlElement, f64)> {
    let page = document();
    let make = |name: &str| -> Option<HtmlElement> {
        wasm_bindgen::JsCast::dyn_into(page.create_element(name).ok()?).ok()
    };
    let blood = make("p")?;
    blood.set_class_name("blood");
    blood.set_attribute("aria-hidden", "true").ok()?;
    let mut at = 0.0;
    for (i, word) in text.split_whitespace().enumerate() {
        let span = make("span")?;
        let count = word.chars().count();
        let time = count as f64 * LETTER + 0.05;
        set(&span, "--at", &format!("{at:.2}s"));
        set(&span, "--for", &format!("{time:.2}s"));
        at += time + LIFT;

        let feet: Vec<usize> = word
            .char_indices()
            .filter(|(_, c)| FEET.contains(*c))
            .map(|(n, _)| n)
            .collect();
        let drips = count > 2 && sky::chance(i + 11) < 0.75 && !feet.is_empty();
        if drips {
            let from = feet[(sky::chance(i + 50) * feet.len() as f64) as usize];
            let to = from + word[from..].chars().next()?.len_utf8();
            let letter = make("b")?;
            letter.set_text_content(Some(&word[from..to]));
            set(
                &letter,
                "--long",
                &format!("{:.2}em", 0.6 + 1.1 * sky::chance(i + 90)),
            );
            set(
                &letter,
                "--run",
                &format!("{:.2}s", 0.9 + 0.7 * sky::chance(i + 130)),
            );
            span.append_with_str_1(&word[..from]).ok()?;
            span.append_child(&letter).ok()?;
            span.append_with_str_1(&word[to..]).ok()?;
        } else {
            span.set_text_content(Some(word));
        }
        blood.append_child(&span).ok()?;
        blood.append_with_str_1(" ").ok()?;
    }
    (at > 0.0).then_some((blood, at))
}
