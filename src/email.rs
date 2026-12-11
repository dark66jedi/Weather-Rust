use anyhow::{Context, Result};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use std::collections::BTreeSet;

const ICON_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/icons_png");

/// Logs in to Gmail. Returns the connection and our own address.
fn connect() -> Result<(SmtpTransport, Mailbox)> {
    let address = std::env::var("GMAIL_ADDRESS").context("GMAIL_ADDRESS is not set")?;
    let password = std::env::var("GMAIL_APP_PASSWORD").context("GMAIL_APP_PASSWORD is not set")?;

    let from: Mailbox = address
        .parse()
        .context("GMAIL_ADDRESS is not a valid email address")?;

    let mailer = SmtpTransport::relay("smtp.gmail.com")
        .context("could not set up the Gmail connection")?
        .credentials(Credentials::new(address, password))
        .build();

    Ok((mailer, from))
}

pub fn send_email(to: &str, subject: &str, html: String, icons: &BTreeSet<String>) -> Result<()> {
    let (mailer, from) = connect()?;

    let mut body = MultiPart::related().singlepart(SinglePart::html(html));

    for icon in icons {
        let path = format!("{ICON_DIR}/{icon}.png");
        let bytes = std::fs::read(&path).with_context(|| format!("could not read {path}"))?;

        body = body.singlepart(
            Attachment::new_inline(format!("{icon}.png"))
                .body(bytes, ContentType::parse("image/png")?),
        );
    }

    let email = Message::builder()
        .from(from)
        .to(to
            .parse()
            .with_context(|| format!("'{to}' is not a valid email address"))?)
        .subject(subject)
        .multipart(body)
        .context("could not build the email")?;

    mailer
        .send(&email)
        .context("Gmail refused to send the email")?;
    Ok(())
}

/// Sends a short plain-text email (confirmations).
pub fn send_text_email(to: &str, subject: &str, text: &str) -> Result<()> {
    let (mailer, from) = connect()?;

    let email = Message::builder()
        .from(from)
        .to(to
            .parse()
            .with_context(|| format!("'{to}' is not a valid email address"))?)
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(text.to_string())
        .context("could not build the email")?;

    mailer
        .send(&email)
        .context("Gmail refused to send the email")?;
    Ok(())
}
