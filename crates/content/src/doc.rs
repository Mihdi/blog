//! The intermediary format. Markdown and tarballs stop at the back-end; what
//! leaves it is this tree, in which maths is already MathML, code is already
//! tokenised, diagrams are already SVG and every medium is already hosted here.
//! There is no raw-HTML node, so nothing in an article can inject markup.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub blocks: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<OutlineEntry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub n: u32,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutlineEntry {
    pub level: u8,
    pub id: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Block {
    Paragraph {
        c: Vec<Inline>,
    },
    Heading {
        level: u8,
        id: String,
        c: Vec<Inline>,
    },
    Code {
        lang: String,
        lines: Vec<Vec<Token>>,
    },
    Math {
        mathml: String,
    },
    Diagram {
        svg: String,
        source: String,
    },
    Quote {
        c: Vec<Block>,
    },
    Alert {
        kind: AlertKind,
        #[serde(default)]
        title: Option<String>,
        c: Vec<Block>,
    },
    List {
        ordered: bool,
        start: u32,
        items: Vec<ListItem>,
    },
    Definitions {
        items: Vec<Definition>,
    },
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Figure {
        media: Media,
    },
    Gallery {
        media: Vec<Media>,
    },
    Youtube {
        id: String,
        start: u32,
        title: String,
    },
    Details {
        open: bool,
        summary: Vec<Inline>,
        c: Vec<Block>,
    },
    Group {
        align: Align,
        c: Vec<Block>,
    },
    Toc,
    Rule,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Inline {
    Text {
        v: String,
    },
    Strong {
        c: Vec<Inline>,
    },
    Em {
        c: Vec<Inline>,
    },
    Strike {
        c: Vec<Inline>,
    },
    Underline {
        c: Vec<Inline>,
    },
    Mark {
        c: Vec<Inline>,
    },
    Sub {
        c: Vec<Inline>,
    },
    Sup {
        c: Vec<Inline>,
    },
    Small {
        c: Vec<Inline>,
    },
    Kbd {
        c: Vec<Inline>,
    },
    Code {
        v: String,
    },
    Math {
        mathml: String,
    },
    Link {
        href: String,
        #[serde(default)]
        title: Option<String>,
        c: Vec<Inline>,
    },
    Media {
        media: Media,
    },
    NoteRef {
        n: u32,
    },
    Break,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    /// `Some` for task lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    pub c: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    pub term: Vec<Inline>,
    pub c: Vec<Block>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// A run of code. `k` is a one-letter class, empty for plain text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Token {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub k: String,
    pub v: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    #[default]
    Image,
    Video,
    Audio,
    /// Anything else an article links to, offered as a download.
    File,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub kind: MediaKind,
    pub src: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Smaller renditions of an image, narrowest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    /// The average colour, shown until the image arrives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default)]
    pub alt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// The width asked for in the Markdown, as a percentage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub width: u32,
    pub src: String,
}

impl Document {
    /// Calls `f` on every medium and every link target, in reading order.
    pub fn visit_assets(&mut self, f: &mut impl FnMut(Asset<'_>)) {
        blocks(&mut self.blocks, f);
        for note in &mut self.notes {
            blocks(&mut note.blocks, f);
        }
    }

    /// The readable text, for search and reading time.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        text_blocks(&self.blocks, &mut out);
        for note in &self.notes {
            text_blocks(&note.blocks, &mut out);
        }
        out
    }
}

pub enum Asset<'a> {
    Media(&'a mut Media),
    Link(&'a mut String),
}

fn blocks(list: &mut [Block], f: &mut impl FnMut(Asset<'_>)) {
    for block in list {
        match block {
            Block::Paragraph { c } | Block::Heading { c, .. } => inlines(c, f),
            Block::Quote { c } | Block::Alert { c, .. } | Block::Group { c, .. } => blocks(c, f),
            Block::List { items, .. } => items.iter_mut().for_each(|i| blocks(&mut i.c, f)),
            Block::Definitions { items } => {
                for item in items {
                    inlines(&mut item.term, f);
                    blocks(&mut item.c, f);
                }
            }
            Block::Table { head, rows, .. } => {
                head.iter_mut().for_each(|c| inlines(c, f));
                rows.iter_mut().flatten().for_each(|c| inlines(c, f));
            }
            Block::Figure { media } => f(Asset::Media(media)),
            Block::Gallery { media } => media.iter_mut().for_each(|m| f(Asset::Media(m))),
            Block::Details { summary, c, .. } => {
                inlines(summary, f);
                blocks(c, f);
            }
            Block::Code { .. }
            | Block::Math { .. }
            | Block::Diagram { .. }
            | Block::Youtube { .. }
            | Block::Toc
            | Block::Rule => {}
        }
    }
}

fn inlines(list: &mut [Inline], f: &mut impl FnMut(Asset<'_>)) {
    for inline in list {
        match inline {
            Inline::Strong { c }
            | Inline::Em { c }
            | Inline::Strike { c }
            | Inline::Underline { c }
            | Inline::Mark { c }
            | Inline::Sub { c }
            | Inline::Sup { c }
            | Inline::Small { c }
            | Inline::Kbd { c } => inlines(c, f),
            Inline::Link { href, c, .. } => {
                f(Asset::Link(href));
                inlines(c, f);
            }
            Inline::Media { media } => f(Asset::Media(media)),
            Inline::Text { .. }
            | Inline::Code { .. }
            | Inline::Math { .. }
            | Inline::NoteRef { .. }
            | Inline::Break => {}
        }
    }
}

fn text_blocks(list: &[Block], out: &mut String) {
    for block in list {
        match block {
            Block::Paragraph { c } | Block::Heading { c, .. } => text_inlines(c, out),
            Block::Quote { c } | Block::Alert { c, .. } | Block::Group { c, .. } => {
                text_blocks(c, out);
            }
            Block::List { items, .. } => items.iter().for_each(|i| text_blocks(&i.c, out)),
            Block::Definitions { items } => {
                for item in items {
                    text_inlines(&item.term, out);
                    out.push(' ');
                    text_blocks(&item.c, out);
                }
            }
            Block::Table { head, rows, .. } => {
                for cell in head.iter().chain(rows.iter().flatten()) {
                    text_inlines(cell, out);
                    out.push(' ');
                }
            }
            Block::Details { summary, c, .. } => {
                text_inlines(summary, out);
                out.push(' ');
                text_blocks(c, out);
            }
            Block::Code { lines, .. } => {
                for line in lines {
                    line.iter().for_each(|t| out.push_str(&t.v));
                    out.push(' ');
                }
            }
            Block::Figure { media } => out.push_str(&media.alt),
            Block::Gallery { media } => media.iter().for_each(|m| {
                out.push_str(&m.alt);
                out.push(' ');
            }),
            Block::Math { .. }
            | Block::Diagram { .. }
            | Block::Youtube { .. }
            | Block::Toc
            | Block::Rule => {}
        }
        out.push('\n');
    }
}

/// The readable text of a run of inlines.
pub fn inline_text(list: &[Inline]) -> String {
    let mut out = String::new();
    text_inlines(list, &mut out);
    out.trim().to_owned()
}

fn text_inlines(list: &[Inline], out: &mut String) {
    for inline in list {
        match inline {
            Inline::Text { v } | Inline::Code { v } => out.push_str(v),
            Inline::Strong { c }
            | Inline::Em { c }
            | Inline::Strike { c }
            | Inline::Underline { c }
            | Inline::Mark { c }
            | Inline::Sub { c }
            | Inline::Sup { c }
            | Inline::Small { c }
            | Inline::Kbd { c }
            | Inline::Link { c, .. } => text_inlines(c, out),
            Inline::Media { media } => out.push_str(&media.alt),
            Inline::Break => out.push(' '),
            Inline::Math { .. } | Inline::NoteRef { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_with_a_type_tag() {
        let block = Block::Paragraph {
            c: vec![Inline::Text { v: "hi".into() }],
        };
        let json = serde_json::to_string(&block).unwrap();
        assert_eq!(json, r#"{"t":"paragraph","c":[{"t":"text","v":"hi"}]}"#);
        assert_eq!(serde_json::from_str::<Block>(&json).unwrap(), block);
    }
}
