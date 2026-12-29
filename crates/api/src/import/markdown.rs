//! Markdown, with everything Typora adds to it, into the intermediary format.
//!
//! comrak turns the Markdown into HTML. That HTML is then read as a tree in
//! which the author's own tags and the generated ones look the same, and only
//! the elements listed here are carried over. Anything else keeps its text and
//! loses its tag, so scripts, styles and event handlers cannot get through.

use super::highlight;
use comrak::{Options, markdown_to_html};
use content::doc::{
    AlertKind, Align, Block, Definition, Document, Inline, ListItem, Media, MediaKind, Note,
    OutlineEntry, inline_text,
};
use math_core::{DocumentConverter, LatexToMathML, MathDisplay};
use scraper::{ElementRef, Html, Node};
use std::collections::HashMap;
use url::Url;

pub struct Parsed {
    pub doc: Document,
    /// From YAML front matter, which Typora can add.
    pub title: Option<String>,
    pub warnings: Vec<String>,
}

pub fn parse(source: &str, id_prefix: &str) -> Parsed {
    let source = source.replace("\r\n", "\n");
    let html = markdown_to_html(&source, &options());
    let tree = Html::parse_fragment(&html);

    let converter = LatexToMathML::new(Default::default(), Vec::new())
        .expect("the converter has no custom commands that could be wrong");
    let mut builder = Builder {
        math: converter.document_converter(),
        id_prefix,
        warnings: Vec::new(),
        outline: Vec::new(),
        ids: HashMap::new(),
        notes: Vec::new(),
        diagrams: 0,
        checkbox: None,
    };
    let blocks = builder.blocks(tree.root_element());
    let doc = Document {
        blocks,
        notes: builder.notes,
        outline: builder.outline,
    };
    Parsed {
        doc,
        title: front_title(&source),
        warnings: builder.warnings,
    }
}

fn options() -> Options<'static> {
    let mut o = Options::default();
    let e = &mut o.extension;
    e.strikethrough = true;
    e.table = true;
    e.autolink = true;
    e.tasklist = true;
    e.superscript = true;
    e.subscript = true;
    e.highlight = true;
    e.footnotes = true;
    e.inline_footnotes = true;
    e.description_lists = true;
    e.alerts = true;
    e.math_dollars = true;
    e.math_code = true;
    e.shortcodes = true;
    e.front_matter_delimiter = Some("---".into());
    o.parse.relaxed_tasklist_matching = true;
    o.render.r#unsafe = true;
    o
}

fn front_title(source: &str) -> Option<String> {
    let front = source.strip_prefix("---\n")?.split("\n---").next()?;
    let title = front.lines().find_map(|l| l.strip_prefix("title:"))?;
    let title = title.trim().trim_matches(['"', '\'']).to_owned();
    (!title.is_empty()).then_some(title)
}

struct Builder<'a> {
    math: DocumentConverter<'a>,
    id_prefix: &'a str,
    warnings: Vec<String>,
    outline: Vec<OutlineEntry>,
    ids: HashMap<String, u32>,
    notes: Vec<Note>,
    diagrams: u32,
    checkbox: Option<bool>,
}

/// A paragraph can turn out to hold something bigger than a paragraph.
enum Piece {
    Inline(Inline),
    Block(Block),
}

impl Builder<'_> {
    fn blocks(&mut self, parent: ElementRef<'_>) -> Vec<Block> {
        let mut out = Vec::new();
        let mut line: Vec<Inline> = Vec::new();
        for child in parent.children() {
            let element = ElementRef::wrap(child);
            if let Some(el) = element
                && is_block(el.value().name())
            {
                flush(&mut line, &mut out);
                self.block(el, &mut out);
                continue;
            }
            let mut pieces = Vec::new();
            self.piece(child.value(), element, &mut pieces);
            place(pieces, &mut line, &mut out);
        }
        flush(&mut line, &mut out);
        out
    }

    fn block(&mut self, el: ElementRef<'_>, out: &mut Vec<Block>) {
        let name = el.value().name();
        match name {
            "p" => {
                let mut pieces = Vec::new();
                self.pieces(el, &mut pieces);
                let mut line = Vec::new();
                place(pieces, &mut line, out);
                flush(&mut line, out);
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let c = trim(self.inlines(el, out));
                let text = inline_text(&c);
                if text.is_empty() {
                    return;
                }
                let level = name.as_bytes()[1] - b'0';
                let id = self.unique_id(&text);
                self.outline.push(OutlineEntry {
                    level,
                    id: id.clone(),
                    text,
                });
                out.push(Block::Heading { level, id, c });
            }
            "pre" => out.push(self.code(el)),
            "blockquote" => out.push(Block::Quote { c: self.blocks(el) }),
            "ul" | "ol" => {
                let start = attr(el, "start").and_then(|s| s.parse().ok()).unwrap_or(1);
                let mut items = Vec::new();
                for li in elements(el, "li") {
                    self.checkbox = None;
                    let c = self.blocks(li);
                    items.push(ListItem {
                        checked: self.checkbox.take(),
                        c,
                    });
                }
                out.push(Block::List {
                    ordered: name == "ol",
                    start,
                    items,
                });
            }
            "dl" => {
                let mut items: Vec<Definition> = Vec::new();
                for child in el.child_elements() {
                    match child.value().name() {
                        "dt" => {
                            let term = trim(self.inlines(child, out));
                            items.push(Definition {
                                term,
                                c: Vec::new(),
                            });
                        }
                        "dd" => {
                            let c = self.blocks(child);
                            if let Some(last) = items.last_mut() {
                                last.c.extend(c);
                            }
                        }
                        _ => {}
                    }
                }
                out.push(Block::Definitions { items });
            }
            "table" => out.push(self.table(el)),
            "hr" => out.push(Block::Rule),
            "details" => {
                let mut summary = Vec::new();
                if let Some(s) = elements(el, "summary").next() {
                    summary = trim(self.inlines(s, out));
                }
                let c = self.blocks(el);
                out.push(Block::Details {
                    open: attr(el, "open").is_some(),
                    summary,
                    c,
                });
            }
            // Read by `details` above.
            "summary" => {}
            "figure" => {
                let mut inner = self.blocks(el);
                let caption = elements(el, "figcaption").next().map(|c| {
                    let mut ignored = Vec::new();
                    inline_text(&self.inlines(c, &mut ignored))
                });
                if let (Some(text), Some(Block::Figure { media })) = (caption, inner.first_mut()) {
                    media.caption = Some(text);
                }
                out.append(&mut inner);
            }
            "figcaption" => {}
            "section" if attr(el, "data-footnotes").is_some() => self.footnotes(el),
            "div" if attr(el, "class").is_some_and(|c| c.starts_with("markdown-alert ")) => {
                out.push(self.alert(el));
            }
            // div, center and the other plain containers.
            _ => {
                let align = match (name, attr(el, "align")) {
                    ("center", _) | (_, Some("center")) => Align::Center,
                    (_, Some("right")) => Align::Right,
                    _ => Align::None,
                };
                let mut c = self.blocks(el);
                if align == Align::None {
                    out.append(&mut c);
                } else if !c.is_empty() {
                    out.push(Block::Group { align, c });
                }
            }
        }
    }

    fn pieces(&mut self, parent: ElementRef<'_>, out: &mut Vec<Piece>) {
        for child in parent.children() {
            self.piece(child.value(), ElementRef::wrap(child), out);
        }
    }

    /// Reads `parent` as a line of text. Blocks found inside go to `blocks`.
    fn inlines(&mut self, parent: ElementRef<'_>, blocks: &mut Vec<Block>) -> Vec<Inline> {
        let mut pieces = Vec::new();
        self.pieces(parent, &mut pieces);
        let mut line = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Inline(i) => line.push(i),
                Piece::Block(b) => blocks.push(b),
            }
        }
        line
    }

    fn piece(&mut self, node: &Node, element: Option<ElementRef<'_>>, out: &mut Vec<Piece>) {
        if let Node::Text(text) = node {
            out.push(Piece::Inline(Inline::Text {
                v: text.replace('\n', " "),
            }));
            return;
        }
        let Some(el) = element else { return };
        let name = el.value().name();
        let wrap: fn(Vec<Inline>) -> Inline = match name {
            "strong" | "b" => |c| Inline::Strong { c },
            "em" | "i" | "cite" | "var" | "dfn" => |c| Inline::Em { c },
            "del" | "s" | "strike" => |c| Inline::Strike { c },
            "u" | "ins" => |c| Inline::Underline { c },
            "mark" => |c| Inline::Mark { c },
            "sub" => |c| Inline::Sub { c },
            "small" => |c| Inline::Small { c },
            "kbd" => |c| Inline::Kbd { c },
            "sup" => {
                if attr(el, "class") == Some("footnote-ref") {
                    if let Ok(n) = el.text().collect::<String>().trim().parse() {
                        out.push(Piece::Inline(Inline::NoteRef { n }));
                    }
                    return;
                }
                |c| Inline::Sup { c }
            }
            _ => {
                self.other_piece(el, out);
                return;
            }
        };
        let mut blocks = Vec::new();
        let c = self.inlines(el, &mut blocks);
        if !c.is_empty() {
            out.push(Piece::Inline(wrap(c)));
        }
        out.extend(blocks.into_iter().map(Piece::Block));
    }

    fn other_piece(&mut self, el: ElementRef<'_>, out: &mut Vec<Piece>) {
        match el.value().name() {
            "br" => out.push(Piece::Inline(Inline::Break)),
            "code" => match attr(el, "data-math-style") {
                Some(style) => out.push(self.maths(&text(el), style == "display")),
                None => out.push(Piece::Inline(Inline::Code { v: text(el) })),
            },
            "span" if attr(el, "data-math-style").is_some() => {
                let display = attr(el, "data-math-style") == Some("display");
                out.push(self.maths(&text(el), display));
            }
            "a" => {
                // Heading anchors and the way back from a footnote are drawn
                // by the front-end.
                let class = attr(el, "class").unwrap_or_default();
                if class == "anchor" || class == "footnote-backref" {
                    return;
                }
                let mut blocks = Vec::new();
                let c = self.inlines(el, &mut blocks);
                match attr(el, "href").and_then(safe_link) {
                    Some(href) => {
                        let title = attr(el, "title").map(str::to_owned);
                        out.push(Piece::Inline(Inline::Link { href, title, c }));
                    }
                    None => out.extend(c.into_iter().map(Piece::Inline)),
                }
                out.extend(blocks.into_iter().map(Piece::Block));
            }
            "img" => {
                let Some(src) = attr(el, "src") else { return };
                let alt = attr(el, "alt").unwrap_or_default().to_owned();
                let caption = attr(el, "title")
                    .filter(|t| !t.trim().is_empty())
                    .map(str::to_owned);
                if let Some((id, start)) = youtube(src) {
                    let title = caption.unwrap_or(alt);
                    out.push(Piece::Block(Block::Youtube { id, start, title }));
                    return;
                }
                out.push(Piece::Inline(Inline::Media {
                    media: Media {
                        src: src.to_owned(),
                        alt,
                        caption,
                        zoom: zoom(el),
                        ..Media::default()
                    },
                }));
            }
            kind @ ("video" | "audio") => {
                let src =
                    attr(el, "src").or_else(|| elements(el, "source").find_map(|s| attr(s, "src")));
                let Some(src) = src else { return };
                let media = Media {
                    kind: if kind == "video" {
                        MediaKind::Video
                    } else {
                        MediaKind::Audio
                    },
                    src: src.to_owned(),
                    alt: attr(el, "aria-label").unwrap_or_default().to_owned(),
                    caption: attr(el, "title").map(str::to_owned),
                    zoom: zoom(el),
                    ..Media::default()
                };
                out.push(Piece::Block(Block::Figure { media }));
            }
            "iframe" | "embed" => {
                let src = attr(el, "src").unwrap_or_default();
                if let Some((id, start)) = youtube(src) {
                    let title = attr(el, "title").unwrap_or_default().to_owned();
                    out.push(Piece::Block(Block::Youtube { id, start, title }));
                } else if let Some(href) = safe_link(src).filter(|s| !s.is_empty()) {
                    self.warnings
                        .push(format!("an embedded page became a link: {src}"));
                    let c = vec![Inline::Text { v: src.to_owned() }];
                    out.push(Piece::Inline(Inline::Link {
                        href,
                        title: None,
                        c,
                    }));
                }
            }
            "input" if attr(el, "type") == Some("checkbox") => {
                self.checkbox = Some(attr(el, "checked").is_some());
            }
            "script" | "style" | "template" | "noscript" | "object" | "form" | "head" | "title" => {
                self.warnings
                    .push(format!("<{}> was removed", el.value().name()));
            }
            // An unknown tag, or a block inside a line: keep what it says.
            name if is_block(name) => {
                let mut blocks = Vec::new();
                self.block(el, &mut blocks);
                out.extend(blocks.into_iter().map(Piece::Block));
            }
            _ => self.pieces(el, out),
        }
    }

    fn maths(&mut self, tex: &str, display: bool) -> Piece {
        let style = if display {
            MathDisplay::Block
        } else {
            MathDisplay::Inline
        };
        match self.math.convert(tex.trim(), style) {
            Ok(result) if display => Piece::Block(Block::Math {
                mathml: result.mathml,
            }),
            Ok(result) => Piece::Inline(Inline::Math {
                mathml: result.mathml,
            }),
            Err(e) => {
                self.warnings
                    .push(format!("maths left as text: {} in {}", e, tex.trim()));
                if display {
                    Piece::Block(Block::Code {
                        lang: "tex".into(),
                        lines: highlight::tokenise(tex.trim(), "tex"),
                    })
                } else {
                    Piece::Inline(Inline::Code { v: tex.to_owned() })
                }
            }
        }
    }

    fn code(&mut self, el: ElementRef<'_>) -> Block {
        let code = elements(el, "code").next();
        let source = text(code.unwrap_or(el));
        let lang = code
            .and_then(|c| attr(c, "class"))
            .and_then(|c| c.split(' ').find_map(|c| c.strip_prefix("language-")))
            .unwrap_or_default()
            .to_lowercase();
        match lang.as_str() {
            "math" | "latex-math" => {
                if let Piece::Block(block) = self.maths(&source, true) {
                    return block;
                }
            }
            "mermaid" => {
                self.diagrams += 1;
                let id = format!("diagram-{}-{}", self.id_prefix, self.diagrams);
                match diagram(&source, &id) {
                    Ok(svg) => return Block::Diagram { svg, source },
                    Err(e) => self
                        .warnings
                        .push(format!("a diagram was left as code: {e}")),
                }
            }
            _ => {}
        }
        let lines = highlight::tokenise(&source, &lang);
        Block::Code { lang, lines }
    }

    fn table(&mut self, el: ElementRef<'_>) -> Block {
        let (mut align, mut head, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        let mut lost = Vec::new();
        for section in el.child_elements() {
            let section_name = section.value().name();
            for tr in elements(section, "tr") {
                let cells: Vec<_> = tr
                    .child_elements()
                    .filter(|c| matches!(c.value().name(), "td" | "th"))
                    .collect();
                if align.is_empty() {
                    align = cells
                        .iter()
                        .map(|c| match attr(*c, "align") {
                            Some("left") => Align::Left,
                            Some("center") => Align::Center,
                            Some("right") => Align::Right,
                            _ => Align::None,
                        })
                        .collect();
                }
                let row: Vec<_> = cells
                    .into_iter()
                    .map(|c| trim(self.inlines(c, &mut lost)))
                    .collect();
                if section_name == "thead" {
                    head = row;
                } else {
                    rows.push(row);
                }
            }
        }
        if !lost.is_empty() {
            self.warnings
                .push("a table cell held a block, which was dropped".into());
        }
        Block::Table { align, head, rows }
    }

    fn alert(&mut self, el: ElementRef<'_>) -> Block {
        let class = attr(el, "class").unwrap_or_default();
        let kind = match class.rsplit('-').next() {
            Some("tip") => AlertKind::Tip,
            Some("important") => AlertKind::Important,
            Some("warning") => AlertKind::Warning,
            Some("caution") => AlertKind::Caution,
            _ => AlertKind::Note,
        };
        let mut title = None;
        let mut c = Vec::new();
        for child in el.child_elements() {
            if attr(child, "class") == Some("markdown-alert-title") {
                // The default title is the front-end's to translate.
                title = Some(text(child)).filter(|t| !t.eq_ignore_ascii_case(alert_name(kind)));
            } else {
                self.block(child, &mut c);
            }
        }
        Block::Alert { kind, title, c }
    }

    fn footnotes(&mut self, el: ElementRef<'_>) {
        for list in elements(el, "ol") {
            for (i, li) in elements(list, "li").enumerate() {
                let blocks = self.blocks(li);
                self.notes.push(Note {
                    n: i as u32 + 1,
                    blocks,
                });
            }
        }
    }

    fn unique_id(&mut self, text: &str) -> String {
        let mut id: String = text
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        while id.contains("--") {
            id = id.replace("--", "-");
        }
        // The prefix keeps headings from taking an id the page itself uses.
        let id = format!("s-{}", id.trim_matches('-'));
        let count = self.ids.entry(id.clone()).or_insert(0);
        *count += 1;
        if *count == 1 {
            id
        } else {
            format!("{id}-{count}")
        }
    }
}

fn alert_name(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Note => "note",
        AlertKind::Tip => "tip",
        AlertKind::Important => "important",
        AlertKind::Warning => "warning",
        AlertKind::Caution => "caution",
    }
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "pre"
            | "blockquote"
            | "ul"
            | "ol"
            | "dl"
            | "table"
            | "hr"
            | "details"
            | "summary"
            | "figure"
            | "figcaption"
            | "section"
            | "div"
            | "center"
            | "article"
            | "aside"
            | "header"
            | "footer"
            | "main"
            | "nav"
            | "address"
    )
}

/// Adds pieces to the current line, ending it wherever a block interrupts.
fn place(pieces: Vec<Piece>, line: &mut Vec<Inline>, out: &mut Vec<Block>) {
    for piece in pieces {
        match piece {
            Piece::Inline(i) => line.push(i),
            Piece::Block(b) => {
                flush(line, out);
                out.push(b);
            }
        }
    }
}

/// Ends a line. A line that holds only media, a bare YouTube address or a
/// table-of-contents marker is not a paragraph.
fn flush(line: &mut Vec<Inline>, out: &mut Vec<Block>) {
    let line = trim(std::mem::take(line));
    if line.is_empty() {
        return;
    }
    let solid: Vec<&Inline> = line
        .iter()
        .filter(|i| {
            !matches!(i, Inline::Break) && !matches!(i, Inline::Text { v } if v.trim().is_empty())
        })
        .collect();
    let media: Vec<Media> = solid
        .iter()
        .filter_map(|i| match i {
            Inline::Media { media } => Some(media.clone()),
            _ => None,
        })
        .collect();
    if !media.is_empty() && media.len() == solid.len() {
        out.push(match <[Media; 1]>::try_from(media) {
            Ok([media]) => Block::Figure { media },
            Err(media) => Block::Gallery { media },
        });
        return;
    }
    if let [only] = solid.as_slice() {
        match only {
            Inline::Text { v } if v.trim().eq_ignore_ascii_case("[toc]") => {
                out.push(Block::Toc);
                return;
            }
            Inline::Link { href, c, .. } if inline_text(c) == *href => {
                if let Some((id, start)) = youtube(href) {
                    out.push(Block::Youtube {
                        id,
                        start,
                        title: String::new(),
                    });
                    return;
                }
            }
            _ => {}
        }
    }
    out.push(Block::Paragraph { c: line });
}

fn trim(mut line: Vec<Inline>) -> Vec<Inline> {
    let blank = |i: &Inline| match i {
        Inline::Text { v } => v.trim().is_empty(),
        Inline::Break => true,
        _ => false,
    };
    while line.first().is_some_and(blank) {
        line.remove(0);
    }
    while line.last().is_some_and(blank) {
        line.pop();
    }
    if let Some(Inline::Text { v }) = line.first_mut() {
        *v = v.trim_start().to_owned();
    }
    if let Some(Inline::Text { v }) = line.last_mut() {
        *v = v.trim_end().to_owned();
    }
    line
}

fn attr<'a>(el: ElementRef<'a>, name: &str) -> Option<&'a str> {
    el.value().attr(name)
}

fn text(el: ElementRef<'_>) -> String {
    el.text().collect()
}

fn elements<'a>(el: ElementRef<'a>, name: &'a str) -> impl Iterator<Item = ElementRef<'a>> {
    el.child_elements()
        .filter(move |c| c.value().name() == name)
}

/// Typora writes `style="zoom:50%"`; people write `width="50%"`.
fn zoom(el: ElementRef<'_>) -> Option<u8> {
    let style = attr(el, "style").unwrap_or_default();
    let from_style = style.split(';').find_map(|rule| {
        let (name, value) = rule.split_once(':')?;
        matches!(name.trim(), "zoom" | "width").then(|| value.trim())
    });
    let value: f32 = from_style
        .or(attr(el, "width"))?
        .strip_suffix('%')?
        .trim()
        .parse()
        .ok()?;
    (value > 0.0 && value < 100.0).then_some(value.max(5.0) as u8)
}

/// The address if it is one a reader can safely follow.
fn safe_link(href: &str) -> Option<String> {
    let href = href.trim();
    match Url::parse(href) {
        Ok(url) => {
            matches!(url.scheme(), "http" | "https" | "mailto" | "tel").then(|| href.to_owned())
        }
        // Relative: a file of the tarball, a heading, or a page of the site.
        Err(url::ParseError::RelativeUrlWithoutBase) => Some(match href.strip_prefix('#') {
            Some(id) => format!("#s-{}", id.trim_start_matches("s-")),
            None => href.to_owned(),
        }),
        Err(_) => None,
    }
}

/// The id and start time of a YouTube address in any of its many forms.
pub fn youtube(address: &str) -> Option<(String, u32)> {
    let address = address.trim();
    let address = if address.starts_with("//") {
        format!("https:{address}")
    } else {
        address.to_owned()
    };
    let url = Url::parse(&address).ok()?;
    let host = url
        .host_str()?
        .trim_start_matches("www.")
        .trim_start_matches("m.")
        .to_owned();
    let mut path = url.path_segments()?;
    let query = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    let id = match host.as_str() {
        "youtu.be" => path.next()?.to_owned(),
        "youtube.com" | "youtube-nocookie.com" | "music.youtube.com" => match path.next()? {
            "watch" => query("v")?,
            "embed" | "shorts" | "live" | "v" => path.next()?.to_owned(),
            _ => return None,
        },
        _ => return None,
    };
    let valid = (6..=20).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let start = query("t")
        .or_else(|| query("start"))
        .map_or(0, |t| seconds(&t));
    valid.then_some((id, start))
}

/// `90`, `90s` and `1m30s`.
fn seconds(t: &str) -> u32 {
    let (mut total, mut number) = (0u32, 0u32);
    for c in t.chars() {
        let unit = match c {
            '0'..='9' => {
                number = number
                    .saturating_mul(10)
                    .saturating_add(c as u32 - '0' as u32);
                continue;
            }
            'h' => 3600,
            'm' => 60,
            _ => 1,
        };
        total = total.saturating_add(number.saturating_mul(unit));
        number = 0;
    }
    total.saturating_add(number)
}

/// Colours that stand for the theme's own, which the front-end cannot know in
/// advance and the reader can switch at any time.
const PAINT: [(&str, &str); 6] = [
    ("#010203", "var(--diagram-fill,#eee)"),
    ("#040506", "var(--diagram-ink,#111)"),
    ("#070809", "var(--diagram-line,#555)"),
    ("#0a0b0c", "var(--diagram-line,#555)"),
    ("#0d0e0f", "var(--diagram-alt,#ddd)"),
    ("#101112", "var(--diagram-page,#fff)"),
];

fn diagram(source: &str, id: &str) -> Result<String, String> {
    let [fill, ink, line, edge, alt, page] = PAINT.map(|(hex, _)| hex);
    let theme = serde_json::json!({
        "theme": "base",
        "themeVariables": {
            "background": page, "primaryColor": fill, "primaryTextColor": ink,
            "primaryBorderColor": line, "lineColor": edge, "textColor": ink,
            "secondaryColor": alt, "secondaryTextColor": ink, "secondaryBorderColor": line,
            "tertiaryColor": alt, "tertiaryTextColor": ink, "tertiaryBorderColor": line,
            "mainBkg": fill, "nodeBorder": line, "clusterBkg": alt, "clusterBorder": line,
            "titleColor": ink, "edgeLabelBackground": page, "nodeTextColor": ink,
            "noteBkgColor": alt, "noteTextColor": ink, "noteBorderColor": line,
            "actorBkg": fill, "actorBorder": line, "actorTextColor": ink, "actorLineColor": line,
            "signalColor": edge, "signalTextColor": ink, "labelBoxBkgColor": alt,
            "labelBoxBorderColor": line, "labelTextColor": ink, "loopTextColor": ink,
            "activationBkgColor": alt, "activationBorderColor": line,
            "sequenceNumberColor": page
        }
    });
    // An author's own `init` line wins over the site's colours.
    let source = if source.contains("%%{init") {
        source.to_owned()
    } else {
        format!("%%{{init: {theme}}}%%\n{source}")
    };
    let output = merman::Renderer::new()
        .render_svg(&source)
        .map_err(|e| e.to_string())?;
    // Several diagrams share a page, so each needs ids of its own.
    let mut svg = output
        .svg()
        .replace("id=\"merman", &format!("id=\"{id}"))
        .replace("#merman", &format!("#{id}"));
    for (hex, var) in PAINT {
        svg = svg.replace(hex, var).replace(&hex.to_uppercase(), var);
    }
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(source: &str) -> Document {
        parse(source, "t").doc
    }

    fn json(source: &str) -> String {
        serde_json::to_string(&doc(source)).unwrap()
    }

    #[test]
    fn typora_extensions() {
        let out = json(
            "---\ntitle: Front\n---\n[TOC]\n\n## A *b*\n\n$x^2$ ==m== H~2~O x^2^ ~~d~~ :smile: \
             <u>u</u> <kbd>K</kbd>\n\n$$\n\\frac{a}{b}\n$$\n\n- [x] done\n- [ ] not\n",
        );
        for wanted in [
            r#""t":"toc""#,
            r#""id":"s-a-b""#,
            r#""t":"math","mathml":"<math>"#,
            r#""t":"mark""#,
            r#""t":"sub""#,
            r#""t":"sup""#,
            r#""t":"strike""#,
            "😄",
            r#""t":"underline""#,
            r#""t":"kbd""#,
            "<mfrac>",
            r#""checked":true"#,
            r#""checked":false"#,
        ] {
            assert!(out.contains(wanted), "{wanted} is missing from {out}");
        }
        assert_eq!(
            parse("---\ntitle: \"Front\"\n---\nx", "t").title.as_deref(),
            Some("Front")
        );
    }

    #[test]
    fn footnotes_are_numbered_and_lose_their_arrows() {
        let doc = doc("a[^x] b[^y] c^[inline]\n\n[^y]: second\n[^x]: first\n");
        assert_eq!(doc.notes.len(), 3);
        assert_eq!(
            doc.notes[0].blocks,
            [Block::Paragraph {
                c: vec![Inline::Text { v: "first".into() }]
            }]
        );
    }

    #[test]
    fn media_alone_become_figures_and_galleries() {
        assert!(matches!(&doc("![a](x.png \"cap\")").blocks[..],
            [Block::Figure { media }] if media.caption.as_deref() == Some("cap")));
        assert!(matches!(&doc("![a](x.png)\n![b](y.png)").blocks[..],
            [Block::Gallery { media }] if media.len() == 2));
        assert!(
            matches!(&doc("<img src=\"x.png\" style=\"zoom: 33%;\" />").blocks[..],
            [Block::Figure { media }] if media.zoom == Some(33))
        );
        assert!(matches!(&doc("<video src=\"v.mp4\"></video>").blocks[..],
            [Block::Figure { media }] if media.kind == MediaKind::Video));
        assert!(
            matches!(&doc("<audio controls><source src=\"v.ogg\"></audio>").blocks[..],
            [Block::Figure { media }] if media.kind == MediaKind::Audio)
        );
    }

    #[test]
    fn youtube_in_every_form() {
        for source in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1m5s",
            "![t](https://youtu.be/dQw4w9WgXcQ?t=65)",
            "<iframe src=\"https://www.youtube.com/embed/dQw4w9WgXcQ?start=65\"></iframe>",
        ] {
            assert!(
                matches!(&doc(source).blocks[..],
                    [Block::Youtube { id, start: 65, .. }] if id == "dQw4w9WgXcQ"),
                "{source}: {:?}",
                doc(source)
            );
        }
        assert_eq!(youtube("https://notyoutube.com/watch?v=dQw4w9WgXcQ"), None);
        // In the middle of a sentence it is only a link.
        assert!(matches!(
            &doc("see https://youtu.be/dQw4w9WgXcQ now").blocks[..],
            [Block::Paragraph { .. }]
        ));
    }

    #[test]
    fn nothing_active_survives() {
        let out = json(
            "<script>alert(1)</script>\n\n<p onclick=\"x()\">hello <b style=\"x\">w</b></p>\n\n\
             [a](javascript:alert(1)) <a href=\" JaVaScRiPt:x\">b</a> <img src=x onerror=alert(1)>",
        );
        for bad in ["script", "onclick", "onerror", "alert"] {
            assert!(!out.to_lowercase().contains(bad), "{bad} in {out}");
        }
        assert!(out.contains("hello"));
    }

    #[test]
    fn alerts_diagrams_and_bad_maths() {
        assert!(json("> [!WARNING]\n> hot").contains(r#""kind":"warning","title":null"#));
        assert!(json("```mermaid\nflowchart LR\n A-->B\n```").contains("var(--diagram-fill"));
        let parsed = parse("$\\nosuchcommand{x}$", "t");
        assert_eq!(parsed.warnings.len(), 1);
    }

    #[test]
    fn a_diagram_label_cannot_carry_markup() {
        for label in [
            "<img src=x onerror=alert(1)>",
            "a <script>alert(1)</script> b",
            "&lt;b&gt;",
        ] {
            let source = format!("```mermaid\nflowchart LR\n A[\"{label}\"]-->B\n```");
            // Refused diagrams become code, which the front-end escapes.
            if let [Block::Diagram { svg, .. }] = &doc(&source).blocks[..] {
                for bad in ["<img", "<script", "<b>", "<foreignObject"] {
                    assert!(!svg.contains(bad), "{svg}");
                }
            }
        }
    }
}
