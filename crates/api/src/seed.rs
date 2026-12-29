//! Fills an empty blog with the sample articles, so the first visit has
//! something to show.

use crate::{
    import::{self, Target},
    state::App,
};
use std::path::PathBuf;

pub async fn run(app: App) {
    let Some(dir) = app.config.seed_dir.clone() else {
        return;
    };
    if let Err(error) = seed(&app, dir).await {
        tracing::error!(
            error = format!("{error:#}"),
            "the sample articles were not imported"
        );
    }
}

pub async fn seed(app: &App, dir: PathBuf) -> anyhow::Result<()> {
    let _turn = app.importing.lock().await;
    // The sequence tells whether there has ever been an article, so deleting
    // the samples does not bring them back.
    let used: bool = sqlx::query_scalar("SELECT is_called FROM articles_seq_seq")
        .fetch_one(&app.db)
        .await?;
    if used {
        return Ok(());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e == "tar" || e == "tgz" || e == "gz")
        })
        .collect();
    files.sort();
    for file in files {
        let result = async {
            let article = import::prepare(app, &file).await?;
            let saved = import::save(app, Target::New, &article).await?;
            sqlx::query("UPDATE articles SET published_at = now() WHERE id = $1")
                .bind(saved.id)
                .execute(&app.db)
                .await?;
            anyhow::Ok(saved.slug)
        };
        match result.await {
            Ok(slug) => tracing::info!(slug, "sample article published"),
            Err(error) => tracing::error!(?file, error = format!("{error:#}"), "sample skipped"),
        }
    }
    Ok(())
}
