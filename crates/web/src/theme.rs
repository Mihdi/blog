//! Turns `theme.toml` into CSS custom properties, and again when it changes.

use anyhow::Context;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fmt::Write,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::{Duration, Instant, SystemTime},
};

#[derive(Debug, Deserialize)]
struct File {
    fonts: BTreeMap<String, String>,
    colors: BTreeMap<String, Pair>,
    tones: Vec<Tone>,
    #[serde(default)]
    faces: Vec<Face>,
}

#[derive(Debug, Deserialize)]
struct Pair {
    light: String,
    dark: String,
}

#[derive(Debug, Deserialize)]
struct Tone {
    #[allow(dead_code)]
    name: String,
    wall: Pair,
    ink: Pair,
    accent: Pair,
    /// The other end of every line of light, for decoration only.
    spark: Option<Pair>,
}

#[derive(Debug, Deserialize)]
struct Face {
    family: String,
    file: String,
    weight: String,
    #[serde(default = "normal")]
    style: String,
    range: Option<String>,
    #[serde(default)]
    preload: bool,
}

fn normal() -> String {
    "normal".into()
}

/// The theme in the shape pages need it.
#[derive(Debug)]
pub struct Look {
    pub css: String,
    pub version: String,
    pub tones: usize,
    pub preload: Vec<String>,
    /// The first wall, for the browser's own chrome, light and dark.
    pub browser: (String, String),
}

pub struct Theme {
    path: PathBuf,
    now: RwLock<Seen>,
}

struct Seen {
    look: Arc<Look>,
    modified: Option<SystemTime>,
    checked: Instant,
}

impl Theme {
    pub fn watch(path: PathBuf) -> anyhow::Result<Theme> {
        let look = Arc::new(read(&path)?);
        let modified = modified(&path);
        Ok(Theme {
            path,
            now: RwLock::new(Seen {
                look,
                modified,
                checked: Instant::now(),
            }),
        })
    }

    pub fn look(&self) -> Arc<Look> {
        let seen = self.now.read().unwrap_or_else(|e| e.into_inner());
        if seen.checked.elapsed() < Duration::from_secs(1) {
            return seen.look.clone();
        }
        drop(seen);
        let mut seen = self.now.write().unwrap_or_else(|e| e.into_inner());
        seen.checked = Instant::now();
        let modified = modified(&self.path);
        if modified != seen.modified {
            seen.modified = modified;
            match read(&self.path) {
                Ok(look) => seen.look = Arc::new(look),
                Err(error) => tracing::error!("the old theme stays: {error:#}"),
            }
        }
        seen.look.clone()
    }
}

fn modified(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn read(path: &PathBuf) -> anyhow::Result<Look> {
    let text = std::fs::read_to_string(path).with_context(|| format!("{}", path.display()))?;
    look(&text).with_context(|| format!("{}", path.display()))
}

fn look(text: &str) -> anyhow::Result<Look> {
    let file: File = toml::from_str(text)?;
    anyhow::ensure!(!file.tones.is_empty(), "there has to be at least one tone");
    let mut css = String::new();
    for f in &file.faces {
        let range = match f.range.as_deref() {
            Some("latin") => {
                "unicode-range:U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD;"
            }
            Some("latin-ext") => {
                "unicode-range:U+0100-0130,U+0132-0151,U+0154-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF;"
            }
            Some("arabic") => {
                "unicode-range:U+0600-06FF,U+0750-077F,U+0870-088E,U+0890-0891,U+0897-08E1,U+08E3-08FF,U+200C-200E,U+2010-2011,U+204F,U+2E41,U+FB50-FDFF,U+FE70-FE74,U+FE76-FEFC;"
            }
            Some(other) => {
                anyhow::bail!("faces: the range \"{other}\" is not latin, latin-ext or arabic")
            }
            None => "",
        };
        writeln!(
            css,
            "@font-face{{font-family:\"{}\";src:url(/assets/fonts/{}) format(\"woff2\");\
             font-weight:{};font-style:{};font-display:swap;{range}}}",
            f.family, f.file, f.weight, f.style
        )?;
    }
    let pair = |p: &Pair| format!("light-dark({},{})", p.light, p.dark);
    css.push_str(":root{color-scheme:light dark;");
    for (name, stack) in &file.fonts {
        write!(css, "--font-{name}:{stack};")?;
    }
    for (name, p) in &file.colors {
        write!(css, "--{name}:{};", pair(p))?;
    }
    css.push_str("}\n:root[data-theme=light]{color-scheme:light}\n:root[data-theme=dark]{color-scheme:dark}\n");
    for (i, t) in file.tones.iter().enumerate() {
        writeln!(
            css,
            "[data-tone=\"{i}\"]{{--wall:{};--wall-ink:{};--accent:{};--spark:{}}}",
            pair(&t.wall),
            pair(&t.ink),
            pair(&t.accent),
            pair(t.spark.as_ref().unwrap_or(&t.accent))
        )?;
    }
    let first = &file.tones[0].wall;
    Ok(Look {
        version: crate::security::short_hash(css.as_bytes()),
        css,
        tones: file.tones.len(),
        preload: file
            .faces
            .iter()
            .filter(|f| f.preload)
            .map(|f| f.file.clone())
            .collect(),
        browser: (first.light.clone(), first.dark.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_theme_is_valid_and_its_fonts_exist() {
        let text = include_str!("../../../theme.toml");
        let look = look(text).unwrap();
        assert!(look.css.contains("--wall:light-dark("));
        let file: File = toml::from_str(text).unwrap();
        for face in file.faces {
            let path = format!("{}/assets/fonts/{}", env!("CARGO_MANIFEST_DIR"), face.file);
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }

    /// WCAG contrast of every pair of colours that text is set in.
    #[test]
    fn every_text_is_readable() {
        let file: File = toml::from_str(include_str!("../../../theme.toml")).unwrap();
        let light = |hex: &str| {
            let c = |i: usize| {
                let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * c(1) + 0.7152 * c(3) + 0.0722 * c(5)
        };
        let check = |what: &str, a: &str, b: &str| {
            let (a, b) = (light(a), light(b));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= 4.5, "{what}: {ratio:.2}");
        };
        for t in &file.tones {
            check(&t.name, &t.wall.light, &t.ink.light);
            check(&t.name, &t.wall.dark, &t.ink.dark);
            check(
                &format!("{} accent", t.name),
                &t.wall.light,
                &t.accent.light,
            );
            check(&format!("{} accent", t.name), &t.wall.dark, &t.accent.dark);
        }
        let c = &file.colors;
        for ground in ["paper", "inset"] {
            for text in ["ink", "faint", "house", "clay", "leaf"] {
                check(text, &c[ground].light, &c[text].light);
                check(text, &c[ground].dark, &c[text].dark);
            }
        }
    }
}
