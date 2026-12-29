use crate::import::ImportError;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use content::dto::ErrorBody;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    BadRequest(String),
    #[error("sign in first")]
    Unauthorised,
    #[error("this account may not do that")]
    Forbidden,
    #[error("too many requests, try again later")]
    TooMany,
    #[error("an article already lives at \"{0}\"; update it instead")]
    SlugTaken(String),
    #[error("the login server cannot be reached")]
    AuthUnavailable,
    #[error(transparent)]
    Import(ImportError),
    #[error("something went wrong on the server")]
    Internal(anyhow::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<anyhow::Error> for Error {
    fn from(e: anyhow::Error) -> Self {
        match e.downcast::<Error>() {
            Ok(e) => e,
            Err(e) => match e.downcast::<ImportError>() {
                Ok(e) => Error::Import(e),
                Err(e) => Error::Internal(e),
            },
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::RowNotFound => Error::NotFound,
            e => Error::Internal(e.into()),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Internal(e.into())
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match &self {
            Error::NotFound => StatusCode::NOT_FOUND,
            Error::BadRequest(_) => StatusCode::BAD_REQUEST,
            Error::Unauthorised => StatusCode::UNAUTHORIZED,
            Error::Forbidden => StatusCode::FORBIDDEN,
            Error::TooMany => StatusCode::TOO_MANY_REQUESTS,
            Error::SlugTaken(_) => StatusCode::CONFLICT,
            Error::AuthUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Error::Import(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Error::Internal(e) => {
                tracing::error!(error = format!("{e:#}"), "request failed");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let error = self.to_string();
        let details = match self {
            Error::Import(e) => e.details,
            _ => Vec::new(),
        };
        (status, Json(ErrorBody { error, details })).into_response()
    }
}
