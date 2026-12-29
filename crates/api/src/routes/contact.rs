use super::ClientIp;
use crate::{
    error::{Error, Result},
    metrics::CONTACTS,
    state::App,
};
use axum::{Json, extract::State, http::StatusCode};
use content::dto::Contact;
use lettre::Address;
use uuid::Uuid;

const MAX_MESSAGE: usize = 10_000;

/// Accepts plain text and nothing else: no files, no formatting, no control
/// characters. The mail itself is sent by [`crate::mail`].
pub async fn receive(
    State(app): State<App>,
    ClientIp(ip): ClientIp,
    Json(contact): Json<Contact>,
) -> Result<StatusCode> {
    let refuse = |what: &str| {
        CONTACTS.with_label_values(&["refused"]).inc();
        Err(Error::BadRequest(what.to_owned()))
    };
    // Robots are told it worked, so they do not try something else.
    if !contact.website.is_empty() {
        CONTACTS.with_label_values(&["robot"]).inc();
        return Ok(StatusCode::ACCEPTED);
    }
    let name = contact.name.trim();
    let email = contact.email.trim();
    let message = contact.message.replace("\r\n", "\n");
    let message = message.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return refuse("name");
    }
    if email.len() > 254 || email.parse::<Address>().is_err() {
        return refuse("email");
    }
    let odd = |c: char| c.is_control() && c != '\n' && c != '\t';
    if message.is_empty() || message.chars().count() > MAX_MESSAGE || message.contains(odd) {
        return refuse("message");
    }
    if !app.contact_limit.allow(ip) {
        CONTACTS.with_label_values(&["limited"]).inc();
        return Err(Error::TooMany);
    }
    sqlx::query("INSERT INTO contact_messages (id, name, email, body) VALUES ($1, $2, $3, $4)")
        .bind(Uuid::new_v4())
        .bind(name)
        .bind(email)
        .bind(message)
        .execute(&app.db)
        .await?;
    CONTACTS.with_label_values(&["accepted"]).inc();
    app.mail_waiting.notify_one();
    Ok(StatusCode::ACCEPTED)
}
