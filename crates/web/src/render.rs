//! Draws the intermediary format as HTML.

use crate::i18n::Texts;
use content::doc::{
    AlertKind, Align, Block, Document, Inline, Media, MediaKind, OutlineEntry, inline_text,
};
use maud::{Html as Markup, html};

/// Markup this server or the back-end made itself.
pub fn raw(markup: impl Into<String>) -> Markup {
    Markup::from_already_escaped(markup.into())
}

pub struct Renderer<'a> {
    t: &'a Texts,
    doc: &'a Document,
    /// Notes whose number appeared since the last block was finished.
    fresh: Vec<u32>,
    seen: Vec<u32>,
}

/// A whole document. Each footnote stands in the margin beside the block that
/// mentions it, and once more at the end for narrow screens.
pub fn document(doc: &Document, t: &Texts) -> Markup {
    let (body, notes) = parts(doc, t);
    html! { @for part in body { (part) } (notes) }
}

/// The same in pieces: every block with the notes that stand beside it, and
/// what comes after the last one.
pub fn parts(doc: &Document, t: &Texts) -> (Vec<Markup>, Markup) {
    let mut r = Renderer {
        t,
        doc,
        fresh: Vec::new(),
        seen: Vec::new(),
    };
    let mut body = Vec::new();
    for block in &doc.blocks {
        let markup = r.block(block);
        let mut beside = Vec::new();
        for n in std::mem::take(&mut r.fresh) {
            if let Some(note) = doc.notes.iter().find(|note| note.n == n) {
                let inner = r.blocks(&note.blocks);
                beside.push(html! {
                    aside.margin role="note" aria-label=(format!("{} {n}", t.get("article.note"))) {
                        sup.margin-n { (n) } (inner)
                    }
                });
            }
        }
        r.fresh.clear();
        body.push(html! { @for note in beside { (note) } (markup) });
    }
    let notes = html! {
        @if !doc.notes.is_empty() {
            section.endnotes aria-labelledby="notes" {
                h2 #notes { (t.get("article.notes")) }
                ol {
                    @for note in &doc.notes {
                        li id=(format!("fn-{}", note.n)) {
                            (r.blocks(&note.blocks))
                            a.back href=(format!("#fnref-{}", note.n))
                                aria-label=(t.get("article.note_back")) { "↑" }
                        }
                    }
                }
            }
        }
    };
    (body, notes)
}

/// The outline as a staircase.
pub fn stairs(outline: &[OutlineEntry]) -> Markup {
    let top = outline.iter().map(|e| e.level).min().unwrap_or(1);
    html! {
        ol.stairs {
            @for e in outline {
                li style=(format!("--step:{}", e.level - top)) {
                    a href=(format!("#{}", e.id)) { (e.text) }
                }
            }
        }
    }
}

pub fn picture(media: &Media, sizes: &str, class: &str, eager: bool) -> Markup {
    let srcset = media
        .variants
        .iter()
        .map(|v| format!("{} {}w", v.src, v.width))
        .collect::<Vec<_>>()
        .join(", ");
    html! {
        img class=[(!class.is_empty()).then_some(class)] src=(media.src) alt=(media.alt)
            width=[media.width] height=[media.height]
            srcset=[(!srcset.is_empty()).then_some(srcset)]
            sizes=[(!media.variants.is_empty()).then_some(sizes)]
            loading=(if eager { "eager" } else { "lazy" })
            fetchpriority=[eager.then_some("high")] decoding="async"
            style=[media.color.as_ref().map(|c| format!("background:{c}"))];
    }
}

impl Renderer<'_> {
    fn blocks(&mut self, list: &[Block]) -> Markup {
        html! { @for b in list { (self.block(b)) } }
    }

    fn block(&mut self, block: &Block) -> Markup {
        let t = self.t;
        match block {
            Block::Paragraph { c } => html! { p { (self.inlines(c)) } },
            Block::Heading { level, id, c } => {
                let inner = html! {
                    (self.inlines(c))
                    a.anchor href=(format!("#{id}")) aria-label=(t.get("article.anchor")) { "§" }
                };
                // The page's own title is the first level.
                match level {
                    1 | 2 => html! { h2 id=(id) { (inner) } },
                    3 => html! { h3 id=(id) { (inner) } },
                    4 => html! { h4 id=(id) { (inner) } },
                    5 => html! { h5 id=(id) { (inner) } },
                    _ => html! { h6 id=(id) { (inner) } },
                }
            }
            Block::Code { lang, lines } => html! {
                figure.code dir="ltr" {
                    @if !lang.is_empty() { figcaption { (lang) } }
                    pre tabindex="0" {
                        code {
                            @for line in lines {
                                span.line {
                                    @for token in line {
                                        @if token.k.is_empty() { (token.v) }
                                        @else { span class=(format!("t-{}", token.k)) { (token.v) } }
                                    }
                                }
                                "\n"
                            }
                        }
                    }
                    button.copy type="button" hidden data-done=(t.get("article.copied")) {
                        (t.get("article.copy"))
                    }
                }
            },
            Block::Math { mathml } => html! {
                div.math tabindex="0" role="group" dir="ltr" { (raw(mathml.as_str())) }
            },
            Block::Diagram { svg, source } => html! {
                figure.diagram dir="ltr" {
                    div.canvas role="img" aria-label=(t.get("article.diagram")) { (raw(svg.as_str())) }
                    details { summary { (t.get("article.diagram_source")) } pre { code { (source) } } }
                }
            },
            Block::Quote { c } => html! { blockquote { (self.blocks(c)) } },
            Block::Alert { kind, title, c } => {
                let (class, key) = match kind {
                    AlertKind::Note => ("note", "alert.note"),
                    AlertKind::Tip => ("tip", "alert.tip"),
                    AlertKind::Important => ("important", "alert.important"),
                    AlertKind::Warning => ("warning", "alert.warning"),
                    AlertKind::Caution => ("caution", "alert.caution"),
                };
                html! {
                    div class=(format!("alert {class}")) role="note" {
                        p.alert-title { (title.as_deref().unwrap_or(t.get(key))) }
                        (self.blocks(c))
                    }
                }
            }
            Block::List {
                ordered,
                start,
                items,
            } => {
                let tasks = items.iter().any(|i| i.checked.is_some());
                // A list of single lines is set tight, without paragraphs.
                let tight = items.iter().all(|i| {
                    i.c.iter()
                        .filter(|b| matches!(b, Block::Paragraph { .. }))
                        .count()
                        <= 1
                });
                let inner = html! {
                    @for item in items {
                        li {
                            @if let Some(done) = item.checked {
                                input type="checkbox" disabled checked[done];
                            }
                            @for b in &item.c {
                                @match b {
                                    Block::Paragraph { c } if tight => { (self.inlines(c)) }
                                    b => { (self.block(b)) }
                                }
                            }
                        }
                    }
                };
                let class = tasks.then_some("tasks");
                if *ordered {
                    html! { ol class=[class] start=[(*start != 1).then_some(start)] { (inner) } }
                } else {
                    html! { ul class=[class] { (inner) } }
                }
            }
            Block::Definitions { items } => html! {
                dl {
                    @for item in items {
                        dt { (self.inlines(&item.term)) }
                        dd { (self.blocks(&item.c)) }
                    }
                }
            },
            Block::Table { align, head, rows } => {
                let style = |i: usize| match align.get(i) {
                    Some(Align::Left) => Some("text-align:left"),
                    Some(Align::Center) => Some("text-align:center"),
                    Some(Align::Right) => Some("text-align:right"),
                    _ => None,
                };
                html! {
                    div.table tabindex="0" role="group" {
                        table {
                            @if !head.is_empty() {
                                thead { tr {
                                    @for (i, c) in head.iter().enumerate() {
                                        th scope="col" style=[style(i)] { (self.inlines(c)) }
                                    }
                                } }
                            }
                            tbody {
                                @for row in rows {
                                    tr {
                                        @for (i, c) in row.iter().enumerate() {
                                            td style=[style(i)] { (self.inlines(c)) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Block::Figure { media } => self.figure(media),
            Block::Gallery { media } => html! {
                div.gallery { @for m in media { (self.figure(m)) } }
            },
            Block::Youtube { id, start, title } => {
                let title = if title.is_empty() {
                    t.get("article.video")
                } else {
                    title
                };
                html! {
                    figure.youtube {
                        iframe src=(format!("https://www.youtube-nocookie.com/embed/{id}?start={start}"))
                            title=(title) loading="lazy"
                            allow="encrypted-media; picture-in-picture; fullscreen"
                            referrerpolicy="strict-origin-when-cross-origin" {}
                    }
                }
            }
            Block::Details { open, summary, c } => html! {
                details.fold open[*open] {
                    summary { (self.inlines(summary)) }
                    (self.blocks(c))
                }
            },
            Block::Group { align, c } => html! {
                div class=(match align { Align::Center => "centred", Align::Right => "flushed", _ => "" }) {
                    (self.blocks(c))
                }
            },
            Block::Toc => html! {
                nav.toc aria-label=(t.get("article.outline")) { (stairs(&self.doc.outline)) }
            },
            Block::Rule => html! { hr; },
        }
    }

    fn figure(&self, media: &Media) -> Markup {
        let style = media.zoom.map(|z| format!("--zoom:{z}%"));
        html! {
            figure.plate class=[media.zoom.map(|_| "zoomed")] style=[style] {
                (self.media(media))
                @if let Some(caption) = &media.caption { figcaption { (caption) } }
            }
        }
    }

    fn media(&self, m: &Media) -> Markup {
        let label = (!m.alt.is_empty()).then_some(&m.alt);
        match m.kind {
            MediaKind::Image => picture(m, "(min-width: 60rem) 48rem, 92vw", "", false),
            MediaKind::Video => html! {
                video src=(m.src) controls playsinline preload="metadata" aria-label=[label] {}
            },
            MediaKind::Audio => html! {
                audio src=(m.src) controls preload="metadata" aria-label=[label] {}
            },
            MediaKind::File => html! { a href=(m.src) download { (m.alt) } },
        }
    }

    fn inlines(&mut self, list: &[Inline]) -> Markup {
        html! { @for i in list { (self.inline(i)) } }
    }

    fn inline(&mut self, inline: &Inline) -> Markup {
        match inline {
            Inline::Text { v } => html! { (v) },
            Inline::Strong { c } => html! { strong { (self.inlines(c)) } },
            Inline::Em { c } => html! { em { (self.inlines(c)) } },
            Inline::Strike { c } => html! { s { (self.inlines(c)) } },
            Inline::Underline { c } => html! { u { (self.inlines(c)) } },
            Inline::Mark { c } => html! { mark { (self.inlines(c)) } },
            Inline::Sub { c } => html! { sub { (self.inlines(c)) } },
            Inline::Sup { c } => html! { sup { (self.inlines(c)) } },
            Inline::Small { c } => html! { small { (self.inlines(c)) } },
            Inline::Kbd { c } => html! { kbd { (self.inlines(c)) } },
            Inline::Code { v } => html! { code dir="ltr" { (v) } },
            Inline::Math { mathml } => raw(mathml.clone()),
            Inline::Break => html! { br; },
            Inline::Media { media } if media.kind == MediaKind::Image => html! {
                span.inline-image { (self.media(media)) }
            },
            Inline::Media { media } => self.media(media),
            Inline::Link { href, title, c } => {
                let away = href.starts_with("http://") || href.starts_with("https://");
                html! {
                    a href=(href) title=[title.as_ref()] rel=[away.then_some("noopener")] {
                        @if inline_text(c).is_empty() && c.is_empty() { (href) }
                        @else { (self.inlines(c)) }
                    }
                }
            }
            Inline::NoteRef { n } => {
                let first = !self.seen.contains(n);
                if first {
                    self.seen.push(*n);
                    self.fresh.push(*n);
                }
                html! {
                    sup.ref {
                        a href=(format!("#fn-{n}")) id=[first.then(|| format!("fnref-{n}"))]
                            aria-label=(format!("{} {n}", self.t.get("article.note"))) { (n) }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use content::{Lang, doc::Note};
    use std::sync::Arc;

    fn text(v: &str) -> Inline {
        Inline::Text { v: v.into() }
    }

    #[test]
    fn escapes_text_and_puts_notes_in_the_margin_once() {
        let doc = Document {
            blocks: vec![Block::Paragraph {
                c: vec![
                    text("<b>&"),
                    Inline::NoteRef { n: 1 },
                    Inline::NoteRef { n: 1 },
                ],
            }],
            notes: vec![Note {
                n: 1,
                blocks: vec![Block::Paragraph { c: vec![text("n")] }],
            }],
            outline: vec![],
        };
        let out = document(&doc, &Texts::new(Lang::En, Arc::default())).into_string();
        assert!(out.contains("&lt;b&gt;&amp;"));
        assert_eq!(out.matches("class=\"margin\"").count(), 1);
        assert_eq!(out.matches("id=\"fnref-1\"").count(), 1);
        assert!(out.contains("id=\"fn-1\""));
    }
}
