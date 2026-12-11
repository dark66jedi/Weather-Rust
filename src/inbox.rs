use anyhow::{Context, Result, anyhow};
use mail_parser::MessageParser;

/// Something a person asked for by email.
#[derive(Debug, PartialEq)]
pub enum Request {
    /// "subscribe <city>", or a reply to a weather email with a city:
    /// add the person, or change their city.
    SetCity {
        email: String,
        city: String,
        country: Option<String>,
    },
    /// "unsubscribe": remove the person.
    Unsubscribe { email: String },
}

/// Reads new requests from the Gmail inbox and marks those emails as read.
/// Emails that aren't requests are left untouched (still unread).
pub fn fetch_requests() -> Result<Vec<Request>> {
    let address = std::env::var("GMAIL_ADDRESS").context("GMAIL_ADDRESS is not set")?;
    let password = std::env::var("GMAIL_APP_PASSWORD").context("GMAIL_APP_PASSWORD is not set")?;

    let client = imap::ClientBuilder::new("imap.gmail.com", 993)
        .connect()
        .context("could not connect to Gmail (IMAP)")?;
    let mut session = client
        .login(&address, &password)
        .map_err(|(e, _client)| anyhow!(e))
        .context("Gmail refused the IMAP login")?;

    session
        .select("INBOX")
        .context("could not open the inbox")?;

    // Only unread emails whose subject could be a request.
    let uids = session
        .uid_search(r#"UNSEEN OR OR SUBJECT "subscribe" SUBJECT "unsubscribe" SUBJECT "weather""#)
        .context("could not search the inbox")?;

    let mut requests = Vec::new();

    for uid in uids {
        // BODY.PEEK reads the email WITHOUT marking it as read.
        let messages = session
            .uid_fetch(uid.to_string(), "BODY.PEEK[]")
            .context("could not download an email")?;

        for message in messages.iter() {
            let Some(raw) = message.body() else { continue };

            if let Some(request) = parse_request(raw) {
                requests.push(request);
                // Mark it as read, so it isn't handled again next hour.
                session
                    .uid_store(uid.to_string(), "+FLAGS (\\Seen)")
                    .context("could not mark an email as read")?;
            }
        }
    }

    session.logout().ok();
    Ok(requests)
}

/// Turns one raw email into a request, or None if it isn't one.
fn parse_request(raw: &[u8]) -> Option<Request> {
    let message = MessageParser::default().parse(raw)?;

    let email = message.from()?.first()?.address()?.to_lowercase();
    let subject = message.subject().unwrap_or("").trim();
    let lower = subject.to_lowercase();

    if lower.starts_with("unsubscribe") {
        return Some(Request::Unsubscribe { email });
    }

    let city_text = if lower.starts_with("subscribe") {
        // "subscribe Porto, PT" -> "Porto, PT" (or the first line of the body if empty)
        let rest = subject["subscribe".len()..].trim();
        if rest.is_empty() {
            first_line(&message.body_text(0)?)?
        } else {
            rest.to_string()
        }
    } else if lower.contains("weather") && !lower.starts_with("weather") {
        // A reply ("Re: Weather ...") -> the first line the person wrote.
        first_line(&message.body_text(0)?)?
    } else {
        return None; // e.g. our own weather email, not a request
    };

    let (city, country) = split_city(&city_text);
    Some(Request::SetCity {
        email,
        city,
        country,
    })
}

/// The first non-empty line that isn't a quote from the original email.
fn first_line(body: &str) -> Option<String> {
    body.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('>'))
        .map(String::from)
}

/// "Porto, PT" -> ("Porto", Some("PT")); "Porto" -> ("Porto", None)
fn split_city(text: &str) -> (String, Option<String>) {
    match text.split_once(',') {
        Some((city, country)) => (city.trim().to_string(), Some(country.trim().to_uppercase())),
        None => (text.trim().to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lettre::message::{Message, MultiPart};

    fn email(from: &str, subject: &str, text: &str) -> Vec<u8> {
        let html = format!("<div>{}</div>", text.replace('\n', "<br>"));
        Message::builder()
            .from(from.parse().unwrap())
            .to("me@gmail.com".parse().unwrap())
            .subject(subject)
            .multipart(MultiPart::alternative_plain_html(text.to_string(), html))
            .unwrap()
            .formatted()
    }

    #[test]
    fn subscribe_with_city_in_subject() {
        let request = parse_request(&email("Ana@Example.com", "subscribe Porto, pt", ""));
        assert_eq!(
            request,
            Some(Request::SetCity {
                email: "ana@example.com".to_string(),
                city: "Porto".to_string(),
                country: Some("PT".to_string()),
            })
        );
    }

    #[test]
    fn subscribe_with_city_in_body() {
        let body = "\r\nTokyo\r\n";
        let request = parse_request(&email("Ana@Example.com", "subscribe", body));
        assert_eq!(
            request,
            Some(Request::SetCity {
                email: "ana@example.com".to_string(),
                city: "Tokyo".to_string(),
                country: None,
            })
        );
    }

    #[test]
    fn unsubscribe() {
        let request = parse_request(&email("Ana@Example.com", "unsubscribe", "\r\nTokyo\r\n"));
        assert_eq!(
            request,
            Some(Request::Unsubscribe {
                email: "ana@example.com".to_string(),
            })
        );
    }

    #[test]
    fn reply_with_new_city() {
        let body = "Madrid\r\n\r\nOn Wed, 10 Dec 2026, me@gmail.com wrote:\r\n> old forecast";
        let request = parse_request(&email(
            "ana@example.com",
            "Re: Weather Wed 10 Dec: 17° / 7°",
            body,
        ));
        assert_eq!(
            request,
            Some(Request::SetCity {
                email: "ana@example.com".to_string(),
                city: "Madrid".to_string(),
                country: None,
            })
        );
    }

    #[test]
    fn our_own_weather_email_is_ignored() {
        let request = parse_request(&email(
            "me@gmail.com",
            "Weather Wed 10 Dec: 17° / 7°",
            "<html>",
        ));
        assert_eq!(request, None);
    }
}
