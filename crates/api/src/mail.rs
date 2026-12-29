//! Sends contact messages by email. They are stored first, so a mail server
//! that is down delays a message instead of losing it.

use crate::{
    config::{Mail, Tls},
    metrics,
    state::App,
};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use sqlx::Row;
use std::time::Duration;
use uuid::Uuid;

type Transport = AsyncSmtpTransport<Tokio1Executor>;

fn transport(config: &Mail) -> anyhow::Result<Transport> {
    let builder = match config.tls {
        Tls::None => Transport::builder_dangerous(&config.host),
        Tls::StartTls => Transport::starttls_relay(&config.host)?,
        Tls::Tls => Transport::relay(&config.host)?,
    };
    let mut builder = builder
        .port(config.port)
        .timeout(Some(Duration::from_secs(20)));
    if let (Some(user), Some(password)) = (&config.username, &config.password) {
        builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
    }
    Ok(builder.build())
}

fn compose(config: &Mail, name: &str, email: &str, body: &str) -> anyhow::Result<Message> {
    Ok(Message::builder()
        .from(config.from.parse()?)
        .to(config.to.parse()?)
        // Answering the mail answers the visitor.
        .reply_to(Mailbox::new(Some(name.to_owned()), email.parse()?))
        .subject(format!("[blog] {name}"))
        .header(ContentType::TEXT_PLAIN)
        .body(format!("{body}\n\n-- \n{name} <{email}>\n"))?)
}

pub async fn deliver_forever(app: App) {
    let transport = match transport(&app.config.mail) {
        Ok(t) => t,
        Err(error) => {
            tracing::error!(%error, "the SMTP settings are wrong; contact messages will wait");
            return;
        }
    };
    loop {
        match deliver_next(&app, &transport).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => tracing::error!(error = format!("{error:#}"), "mail queue"),
        }
        tokio::select! {
            () = app.mail_waiting.notified() => {}
            () = tokio::time::sleep(Duration::from_secs(30)) => {}
        }
    }
}

/// Sends one waiting message. Answers whether there was one.
async fn deliver_next(app: &App, transport: &Transport) -> anyhow::Result<bool> {
    // Claiming a message pushes its next try back, so a crash cannot send it
    // in a tight loop, and each failure waits twice as long, up to a day.
    let row = sqlx::query(
        "UPDATE contact_messages
         SET attempts = attempts + 1,
             next_try = now() + least(interval '1 minute' * power(2, attempts), interval '1 day')
         WHERE id = (SELECT id FROM contact_messages
                     WHERE sent_at IS NULL AND next_try <= now() AND attempts < 30
                     ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING id, name, email, body",
    )
    .fetch_optional(&app.db)
    .await?;
    let Some(row) = row else { return Ok(false) };
    let id: Uuid = row.get("id");
    let message = compose(
        &app.config.mail,
        row.get("name"),
        row.get("email"),
        row.get("body"),
    )?;
    match transport.send(message).await {
        Ok(_) => {
            sqlx::query("UPDATE contact_messages SET sent_at = now() WHERE id = $1")
                .bind(id)
                .execute(&app.db)
                .await?;
            metrics::MAILS.with_label_values(&["sent"]).inc();
        }
        Err(error) => {
            metrics::MAILS.with_label_values(&["failed"]).inc();
            tracing::error!(%id, %error, "a contact message was not sent; it will be tried again");
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitors_cannot_add_headers() {
        let config = Mail {
            host: "x".into(),
            port: 25,
            tls: Tls::None,
            username: None,
            password: None,
            from: "Blog <b@example.org>".into(),
            to: crate::config::DEFAULT_CONTACT_TO.into(),
        };
        let mail = compose(
            &config,
            "Eve\r\nBcc: all@example.org",
            "eve@example.org",
            "hé",
        )
        .unwrap();
        let text = String::from_utf8(mail.formatted()).unwrap();
        let headers = text.split("\r\n\r\n").next().unwrap();
        assert!(!headers.lines().any(|l| l.starts_with("Bcc:")), "{headers}");
        assert!(headers.contains("text/plain"));
    }
}
