use crate::{
    error::{Error, Result},
    import::media::disk_path,
    state::App,
};
use axum::{
    extract::{Path, Request, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use tower_http::services::ServeFile;

/// Serves a stored medium, with byte ranges so videos can be sought in.
pub async fn serve(
    State(app): State<App>,
    Path(file): Path<String>,
    request: Request,
) -> Result<Response> {
    let tame = file.len() > 2
        && file
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    if !tame || file.contains("..") {
        return Err(Error::NotFound);
    }
    let path = disk_path(&app.config.media_dir, &file);
    let response = ServeFile::new(path)
        .try_call(request)
        .await
        .map_err(|_| Error::NotFound)?;
    if response.status() == 404 {
        return Err(Error::NotFound);
    }
    let mut response = response.into_response();
    let headers = response.headers_mut();
    // The name is a hash of the content, so the content can never change.
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // An SVG opened on its own could otherwise run scripts on this site.
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
    );
    if file.ends_with(".zip") || file.ends_with(".txt") {
        headers.insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static("attachment"),
        );
    }
    Ok(response)
}
