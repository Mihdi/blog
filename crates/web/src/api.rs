//! Talks to the REST API.

use axum::http::{Method, StatusCode};
use content::{
    Lang,
    doc::Document,
    dto::{
        AdminArticle, Article, ArticleCard, Contact, ErrorBody, Event, Imported, Page, Publish,
        StringEntry, StringUpdate, TagCount,
    },
};
use reqwest::{Client, RequestBuilder, Response};
use serde::de::DeserializeOwned;
use std::{
    collections::{BTreeMap, HashMap},
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Debug)]
pub enum ApiError {
    /// The API said no, and why.
    Refused(StatusCode, ErrorBody),
    /// There was no usable answer.
    Down(reqwest::Error),
}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        ApiError::Down(e)
    }
}

type Result<T> = std::result::Result<T, ApiError>;
pub type Strings = Arc<BTreeMap<String, String>>;

/// How long texts and tags are reused. Changes made in the admin show at once.
const FRESH: Duration = Duration::from_secs(5);

pub struct Api {
    http: Client,
    base: String,
    strings: Mutex<HashMap<Lang, (Instant, Strings)>>,
}

pub struct Search<'a> {
    pub lang: Lang,
    pub q: &'a str,
    pub tag: &'a str,
    pub page: i64,
    pub per_page: u8,
}

impl Api {
    pub fn new(base: &str) -> Api {
        let http = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .build()
            .unwrap_or_default();
        Api {
            http,
            base: format!("{base}/api/v1"),
            strings: Mutex::default(),
        }
    }

    fn call(&self, method: Method, path: &str) -> RequestBuilder {
        self.http.request(method, format!("{}{path}", self.base))
    }

    fn get(&self, path: &str) -> RequestBuilder {
        self.call(Method::GET, path)
            .timeout(Duration::from_secs(10))
    }

    pub async fn articles(&self, s: Search<'_>) -> Result<Page<ArticleCard>> {
        let (page, per_page) = (s.page.to_string(), s.per_page.to_string());
        let query = [
            ("lang", s.lang.code()),
            ("q", s.q),
            ("tag", s.tag),
            ("page", &page),
            ("per_page", &per_page),
        ];
        json(self.get("/articles").query(&query)).await
    }

    pub async fn all_articles(&self, lang: Lang) -> Result<Vec<ArticleCard>> {
        let mut all = Vec::new();
        for page in 1.. {
            let page = page.to_string();
            let query = [("lang", lang.code()), ("per_page", "50"), ("page", &page)];
            let found: Page<ArticleCard> = json(self.get("/articles").query(&query)).await?;
            let done = found.items.len() < 50;
            all.extend(found.items);
            if done {
                break;
            }
        }
        Ok(all)
    }

    pub async fn article(&self, slug: &str, lang: Lang, token: Option<&str>) -> Result<Article> {
        let slug = percent_encoding::utf8_percent_encode(slug, percent_encoding::NON_ALPHANUMERIC);
        let request = match token {
            Some(token) => self
                .get(&format!("/admin/drafts/{slug}"))
                .bearer_auth(token),
            None => self.get(&format!("/articles/{slug}")),
        };
        json(request.query(&[("lang", lang.code())])).await
    }

    pub async fn tags(&self) -> Result<Vec<TagCount>> {
        json(self.get("/tags")).await
    }

    pub async fn about(&self, lang: Lang) -> Result<Document> {
        json(self.get("/pages/about").query(&[("lang", lang.code())])).await
    }

    pub async fn strings(&self, lang: Lang) -> Result<Strings> {
        let kept = self.kept().get(&lang).cloned();
        if let Some((at, strings)) = &kept
            && at.elapsed() < FRESH
        {
            return Ok(strings.clone());
        }
        match json(self.get(&format!("/strings/{lang}"))).await {
            Ok(fresh) => {
                let fresh: Strings = Arc::new(fresh);
                self.kept().insert(lang, (Instant::now(), fresh.clone()));
                Ok(fresh)
            }
            // Old words are better than none.
            Err(e) => kept.map(|(_, s)| s).ok_or(e),
        }
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, HashMap<Lang, (Instant, Strings)>> {
        self.strings.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub async fn contact(&self, contact: &Contact, ip: IpAddr) -> Result<()> {
        let request = self
            .call(Method::POST, "/contact")
            .timeout(Duration::from_secs(10));
        check(request.header("x-real-ip", ip.to_string()).json(contact))
            .await
            .map(drop)
    }

    pub async fn event(&self, event: &Event, ip: IpAddr, agent: &str) -> Result<()> {
        let request = self
            .call(Method::POST, "/events")
            .timeout(Duration::from_secs(5));
        let request = request
            .header("x-real-ip", ip.to_string())
            .header("user-agent", agent);
        check(request.json(event)).await.map(drop)
    }

    pub async fn admin_articles(&self, token: &str, lang: Lang) -> Result<Vec<AdminArticle>> {
        let request = self.get("/admin/articles").query(&[("lang", lang.code())]);
        json(request.bearer_auth(token)).await
    }

    /// Creates an article, or updates `id`. No time limit: media may have to
    /// be downloaded.
    pub async fn import(
        &self,
        token: &str,
        id: Option<Uuid>,
        body: reqwest::Body,
    ) -> Result<Imported> {
        let request = match id {
            Some(id) => self.call(Method::PUT, &format!("/admin/articles/{id}")),
            None => self.call(Method::POST, "/admin/articles"),
        };
        json(request.bearer_auth(token).body(body)).await
    }

    pub async fn publish(&self, token: &str, id: Uuid, published: bool) -> Result<()> {
        let request = self.call(Method::PATCH, &format!("/admin/articles/{id}"));
        check(request.bearer_auth(token).json(&Publish { published }))
            .await
            .map(drop)
    }

    pub async fn delete(&self, token: &str, id: Uuid) -> Result<()> {
        let request = self.call(Method::DELETE, &format!("/admin/articles/{id}"));
        check(request.bearer_auth(token)).await.map(drop)
    }

    pub async fn all_strings(&self, token: &str) -> Result<Vec<StringEntry>> {
        json(self.get("/admin/strings").bearer_auth(token)).await
    }

    pub async fn set_strings(&self, token: &str, changes: &[StringUpdate]) -> Result<()> {
        let request = self.call(Method::PUT, "/admin/strings");
        check(request.bearer_auth(token).json(changes)).await?;
        self.kept().clear();
        Ok(())
    }
}

async fn check(request: RequestBuilder) -> Result<Response> {
    let response = request.send().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.json().await.unwrap_or_else(|_| ErrorBody {
        error: status.to_string(),
        details: Vec::new(),
    });
    Err(ApiError::Refused(status, body))
}

async fn json<T: DeserializeOwned>(request: RequestBuilder) -> Result<T> {
    Ok(check(request).await?.json().await?)
}
