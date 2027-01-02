//! Pages that belong to one article. What moves on them is in the client.

use super::Visit;
use crate::{i18n::Texts, render};
use content::doc::{Block, Document, inline_text};
use maud::{Html as Markup, html};

/// The sky behind Endymion, drawn by `crates/client/src/endymion.rs`.
pub fn firmament(visit: &Visit) -> Markup {
    html! {
        div.firmament aria-hidden="true" data-sky=(format!("/assets/sky.bin?v={}", visit.app.version)) {
            canvas {}
        }
    }
}

/// Every paragraph gets a part of the night to itself, and the photograph at
/// the end gets the whole window.
pub fn endymion(doc: &Document, t: &Texts) -> Markup {
    let (parts, notes) = render::parts(doc, t);
    let end = doc
        .blocks
        .iter()
        .rposition(|b| matches!(b, Block::Figure { .. }))
        .unwrap_or(parts.len());
    let (story, after) = parts.split_at(end);
    html! {
        @for (part, block) in story.iter().zip(&doc.blocks) {
            section.part.verse[is_verse(block)] { div.words { (part) } }
        }
        @if let Some((picture, credits)) = after.split_first() {
            section.revelation {
                div.sight { (picture) }
                div.credits { @for part in credits { (part) } }
            }
        }
        (notes)
    }
}

/// The shortest paragraphs are written large.
fn is_verse(block: &Block) -> bool {
    matches!(block, Block::Paragraph { c } if inline_text(c).chars().count() < 140)
}
