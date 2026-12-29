use super::articles::{LangQuery, read};
use crate::{
    auth::Admin,
    db,
    error::{Error, Result},
    import::{self, ImportError, Target, media},
    metrics,
    state::App,
    strings,
};
use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::StatusCode,
};
use content::dto::{AdminArticle, Article, Imported, Publish, StringEntry, StringUpdate};
use futures_util::StreamExt;
use sqlx::Row;
use std::time::Instant;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

pub async fn list(
    _: Admin,
    State(app): State<App>,
    Query(query): Query<LangQuery>,
) -> Result<Json<Vec<AdminArticle>>> {
    let rows = db::list_all(&app.db, query.lang()?).await?;
    Ok(Json(
        rows.iter()
            .map(|row| AdminArticle {
                id: row.get("id"),
                revision: row.get("revision"),
                published_at: row.get("published_at"),
                card: db::card(row),
            })
            .collect(),
    ))
}

/// `POST` with the tarball as the body. The article starts as a draft.
pub async fn create(
    _: Admin,
    State(app): State<App>,
    body: Body,
) -> Result<(StatusCode, Json<Imported>)> {
    Ok((StatusCode::CREATED, import(&app, Target::New, body).await?))
}

/// `PUT` with the new tarball as the body. A published article stays published.
pub async fn update(
    _: Admin,
    State(app): State<App>,
    Path(id): Path<Uuid>,
    body: Body,
) -> Result<Json<Imported>> {
    import(&app, Target::Existing(id), body).await
}

async fn import(app: &App, target: Target, body: Body) -> Result<Json<Imported>> {
    let start = Instant::now();
    let result = import_body(app, target, body).await;
    let outcome = if result.is_ok() { "ok" } else { "refused" };
    metrics::IMPORTS
        .with_label_values(&[outcome])
        .observe(start.elapsed().as_secs_f64());
    result.map(Json)
}

async fn import_body(app: &App, target: Target, body: Body) -> Result<Imported> {
    let temp = tempfile::NamedTempFile::new()?;
    let mut file = tokio::fs::File::from_std(temp.reopen()?);
    let limit = app.config.max_upload_bytes;
    let mut size = 0;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| Error::BadRequest("the upload was cut short".into()))?;
        size += chunk.len() as u64;
        if size > limit {
            let message = format!("The tarball is over {} MB.", limit >> 20);
            return Err(Error::Import(ImportError::new(message)));
        }
        file.write_all(&chunk).await?;
    }
    file.flush().await?;

    let _turn = app.importing.lock().await;
    let result = async {
        let article = import::prepare(app, temp.path()).await?;
        let saved = import::save(app, target, &article).await?;
        anyhow::Ok((saved, article))
    }
    .await;
    media::sweep(app).await?;
    let (saved, article) = result?;
    Ok(Imported {
        id: saved.id,
        slug: saved.slug,
        revision: saved.revision,
        langs: article.translations.into_keys().collect(),
        warnings: article.warnings,
    })
}

pub async fn publish(
    _: Admin,
    State(app): State<App>,
    Path(id): Path<Uuid>,
    Json(change): Json<Publish>,
) -> Result<StatusCode> {
    let done = sqlx::query(
        "UPDATE articles
         SET published_at = CASE WHEN $2 THEN coalesce(published_at, now()) END
         WHERE id = $1",
    )
    .bind(id)
    .bind(change.published)
    .execute(&app.db)
    .await?;
    if done.rows_affected() == 0 {
        Err(Error::NotFound)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

pub async fn delete(_: Admin, State(app): State<App>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let _turn = app.importing.lock().await;
    let done = sqlx::query("DELETE FROM articles WHERE id = $1")
        .bind(id)
        .execute(&app.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    media::sweep(&app).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// An article whether it is published or not.
pub async fn draft(
    _: Admin,
    State(app): State<App>,
    Path(slug): Path<String>,
    Query(query): Query<LangQuery>,
) -> Result<Json<Article>> {
    read(&app, &slug, query.lang()?, true).await
}

pub async fn strings(_: Admin, State(app): State<App>) -> Result<Json<Vec<StringEntry>>> {
    Ok(Json(strings::entries(&app.strings, &app.db).await?))
}

pub async fn set_strings(
    _: Admin,
    State(app): State<App>,
    Json(changes): Json<Vec<StringUpdate>>,
) -> Result<StatusCode> {
    for change in &changes {
        if change.value.as_ref().is_some_and(|v| v.len() > 100_000) {
            return Err(Error::BadRequest(format!("{} is too long", change.key)));
        }
        if !strings::set(&app.strings, &app.db, change).await? {
            return Err(Error::BadRequest(format!(
                "there is no text called {}",
                change.key
            )));
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
