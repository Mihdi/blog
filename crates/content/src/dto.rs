//! REST payloads.

use crate::{
    Lang, Scene,
    doc::{Document, Media},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// An article as it appears in a list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArticleCard {
    pub slug: String,
    /// The language of this card, which can differ from the one asked for.
    pub lang: Lang,
    pub langs: Vec<Lang>,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    /// A stable number the front-end turns into a colour and a pattern.
    pub seq: i64,
    pub cover: Option<Media>,
    /// The page this article has to itself, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<Scene>,
    pub reading_minutes: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub published: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Article {
    #[serde(flatten)]
    pub card: ArticleCard,
    pub doc: Document,
    /// The article one step deeper. The last one leads back to the first.
    pub next: Option<Box<ArticleCard>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdminArticle {
    pub id: Uuid,
    pub revision: i32,
    pub published_at: Option<DateTime<Utc>>,
    #[serde(flatten)]
    pub card: ArticleCard,
}

/// What an import answers with.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Imported {
    pub id: Uuid,
    pub slug: String,
    pub revision: i32,
    pub langs: Vec<Lang>,
    /// Things worth knowing that did not prevent the import.
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Publish {
    pub published: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub name: String,
    pub email: String,
    pub message: String,
    /// A field people never see. Only robots fill it in.
    #[serde(default)]
    pub website: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    View,
    /// Sent when the visitor leaves an article.
    Read,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub kind: EventKind,
    /// `home`, `article`, `about` or `contact`.
    pub page: String,
    #[serde(default)]
    pub slug: Option<String>,
    pub lang: Lang,
    /// The host the visitor came from, never the full address.
    #[serde(default)]
    pub referrer: Option<String>,
    #[serde(default)]
    pub width: u32,
    /// How far down they read, in percent.
    #[serde(default)]
    pub depth: u8,
    #[serde(default)]
    pub seconds: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StringEntry {
    pub key: String,
    /// `text` for a line, `markdown` for a whole page.
    pub kind: String,
    pub hint: String,
    pub values: BTreeMap<Lang, StringValue>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StringValue {
    pub value: String,
    pub default: String,
    pub custom: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StringUpdate {
    pub key: String,
    pub lang: Lang,
    /// `None` puts the default back.
    pub value: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErrorBody {
    pub error: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
}
