use anyhow::{Context, Result};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use std::collections::BTreeSet;

const ICON_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/icons_png");

pub fn send_email(subject: &str, html: String, icons: &BTreeSet<String>) -> Result<()> {
    let address = std::env::var("GMAIL_ADDRESS").context("GMAIL_ADDRESS is not set")?;
    let password = std::env::var("GMAIL_APP_PASSWORD").context("GMAIL_APP_PASSWORD is not set")?;
    let receiver_address =
        std::env::var("RECEIVER_ADDRESS").context("RECEIVER_ADDRESS is not set")?;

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
        .from(
            address
                .parse()
                .context("GMAIL_ADDRESS is not a valid email address")?,
        )
        .to(receiver_address
            .parse()
            .context("RECEIVER_ADDRESS is not a valid email address")?)
        .subject(subject)
        .multipart(body)
        .context("could not build the email")?;

    let mailer = SmtpTransport::relay("smtp.gmail.com")
        .context("could not set up the Gmail connection")?
        .credentials(Credentials::new(address, password))
        .build();

    mailer
        .send(&email)
        .context("Gmail refused to send the email")?;
    Ok(())
}
