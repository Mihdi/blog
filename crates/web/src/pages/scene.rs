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
        // Letters that run into each other and shine, for the last sentence.
        svg.wet width="0" height="0" aria-hidden="true" {
            filter #wet x="-5%" y="-15%" width="110%" height="160%" color-interpolation-filters="sRGB" {
                feGaussianBlur in="SourceGraphic" stdDeviation="1.5" result="soft" {}
                feColorMatrix in="soft" values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 15 -5.5" result="run" {}
                feMerge result="body" { feMergeNode in="run" {} feMergeNode in="SourceGraphic" {} }
                feGaussianBlur in="body" stdDeviation="1.1" result="round" {}
                feSpecularLighting in="round" surfaceScale="3.5" specularConstant=".9" specularExponent="22"
                    lighting-color="#ffffff" result="shine" { feDistantLight azimuth="235" elevation="48" {} }
                feComposite in="shine" in2="body" operator="in" result="shine" {}
                feComposite in="body" in2="shine" operator="arithmetic" k1="0" k2="1" k3=".55" k4="0" {}
            }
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
