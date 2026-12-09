use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use chrono::{Local, NaiveDate};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use serde::Deserialize;

const API_URL: &str = "https://api.open-meteo.com/v1/forecast";
const LOCATION: &str = "Lisbon";

const ICON_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/icons_png");
const ENV_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/.env");

// The JSON file is copied into the program when it compiles.
const WEATHER_CODES_JSON: &str = include_str!("../weather_codes.json");

#[derive(Debug, Deserialize)]
struct Forecast {
    daily: Daily,
    hourly: Hourly,
}

#[derive(Debug, Deserialize)]
struct Daily {
    #[serde(rename = "temperature_2m_max")]
    max_temp: Vec<f32>,
    #[serde(rename = "temperature_2m_min")]
    min_temp: Vec<f32>,
    weather_code: Vec<u8>,
    #[serde(rename = "precipitation_probability_max")]
    max_rain_chance: Vec<u8>,
}

#[derive(Debug, Deserialize)]
struct Hourly {
    time: Vec<String>,
    #[serde(rename = "temperature_2m")]
    temp: Vec<f32>,
    #[serde(rename = "precipitation_probability")]
    rain_chance: Vec<u8>,
    weather_code: Vec<u8>,
    is_day: Vec<u8>,
}

// One entry of weather_codes.json.
#[derive(Debug, Deserialize)]
struct WeatherCode {
    description: String,
    day: String,
    night: String,
}

// Weather code (0, 1, 2, ...) -> its description and icons.
type WeatherCodes = HashMap<u8, WeatherCode>;

fn fetch_forecast(
    client: &reqwest::blocking::Client,
    today: NaiveDate,
    tomorrow: NaiveDate,
) -> Result<Forecast> {
    let start_date = today.to_string();
    let end_date = tomorrow.to_string();

    let response = client
        .get(API_URL)
        .query(&[
            ("latitude", "38.7327815"),
            ("longitude", "-9.1482289"),
            (
                "hourly",
                "temperature_2m,precipitation_probability,weather_code,is_day",
            ),
            (
                "daily",
                "temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max",
            ),
            ("timezone", "Europe/Lisbon"),
            ("start_date", &start_date),
            ("end_date", &end_date),
        ])
        .send()
        .context("Could not reach Open-Meteo")?
        .error_for_status()
        .context("Open-Meteo rejected the request")?;

    response.json().context("Could not parse the forecast JSON")
}

/// Looks up a weather code and returns (description, icon name).
fn describe(codes: &WeatherCodes, code: u8, is_day: bool) -> (&str, &str) {
    match codes.get(&code) {
        Some(c) if is_day => (&c.description, &c.day),
        Some(c) => (&c.description, &c.night),
        None => ("Unknown weather", "not-available"),
    }
}

/// An <img> tag pointing at an icon attached to the email.
fn img(icon: &str, alt: &str, size: u32) -> String {
    format!(
        r#"<img src="cid:{icon}.png" width="{size}" height="{size}" alt="{alt}" style="display:block;margin:0 auto">"#
    )
}

// Builds the email body
fn build_html(
    forecast: &Forecast,
    codes: &WeatherCodes,
    today: NaiveDate,
    tomorrow: NaiveDate,
) -> (String, BTreeSet<String>) {
    let mut html = String::new();
    let mut icons = BTreeSet::new();

    let d = &forecast.daily;
    let h = &forecast.hourly;

    // ---- Today's summary card (daily index 0 = today) ----
    let (description, icon) = describe(codes, d.weather_code[0], true);
    icons.insert(icon.to_string());

    html.push_str(&format!(
        r#"<div style="background:#eef3fa;padding:16px 8px;font-family:Roboto,Helvetica,Arial,sans-serif;color:#202124">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:440px;margin:0 auto;border-collapse:collapse">
<tr><td style="background:#1a73e8;background-image:linear-gradient(135deg,#4f8ef7,#1a56c4);border-radius:20px;padding:24px;color:#ffffff;text-align:center">
  <div style="font-size:15px;opacity:0.85">{LOCATION} · {date}</div>
  {image}
  <div style="font-size:20px;font-weight:500">{description}</div>
  <div style="font-size:46px;font-weight:300;margin-top:6px">{max:.0}°<span style="font-size:26px;opacity:0.7"> / {min:.0}°</span></div>
  <div style="font-size:16px;margin-top:4px">💧 {rain}% chance of rain</div>
</td></tr>
<tr><td style="height:16px"></td></tr>
<tr><td style="background:#ffffff;border-radius:20px;padding:4px 16px 12px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="border-collapse:collapse">
"#,
        date = today.format("%A, %-d %B"),
        image = img(icon, description, 120),
        max = d.max_temp[0],
        min = d.min_temp[0],
        rain = d.max_rain_chance[0],
    ));

    // ---- One row per hour, from 9am today to 9am tomorrow ----
    let start = format!("{today}T09:00");
    let end = format!("{tomorrow}T09:00");

    html.push_str(&day_heading("Today"));

    for i in 0..h.time.len() {
        // The times are "YYYY-MM-DDTHH:MM", which sort correctly as plain text.
        if h.time[i] < start || h.time[i] > end {
            continue;
        }

        if h.time[i].ends_with("T00:00") {
            html.push_str(&day_heading(&tomorrow.format("%A").to_string()));
        }

        let (description, icon) = describe(codes, h.weather_code[i], h.is_day[i] == 1);
        icons.insert(icon.to_string());

        let rain_color = if h.rain_chance[i] == 0 {
            "#9aa0a6"
        } else {
            "#1a73e8"
        };

        html.push_str(&format!(
            r#"<tr style="border-top:1px solid #f1f3f4">
  <td style="padding:6px 0;width:64px;font-size:15px;color:#5f6368">{time}</td>
  <td style="width:60px">{image}</td>
  <td style="font-size:18px;font-weight:500;padding-left:8px">{temp:.0}°</td>
  <td style="text-align:right;font-size:15px;color:{rain_color}">💧 {rain}%</td>
</tr>
"#,
            time = &h.time[i][11..16],
            image = img(icon, description, 44),
            temp = h.temp[i],
            rain = h.rain_chance[i],
        ));
    }

    html.push_str(
        r#"</table>
</td></tr>
<tr><td style="padding:12px;text-align:center;font-size:11px;color:#9aa0a6">Weather data by Open-Meteo.com · Icons by Meteocons</td></tr>
</table>
</div>"#,
    );

    (html, icons)
}

// A small heading row inside the hourly list ("Today", "Wednesday", ...).
fn day_heading(text: &str) -> String {
    format!(
        r#"<tr><td colspan="4" style="padding:14px 0 6px;font-size:13px;font-weight:600;color:#5f6368;text-transform:uppercase;letter-spacing:0.5px">{text}</td></tr>
"#
    )
}

fn send_email(subject: &str, html: String, icons: &BTreeSet<String>) -> Result<()> {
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

fn main() -> Result<()> {
    println!("=========== Log from {} ===========", Local::now().format("%Y-%m-%d %H:%M"));

    let preview = std::env::args().any(|arg| arg == "--preview");

    let codes: WeatherCodes =
        serde_json::from_str(WEATHER_CODES_JSON).context("weather_codes.json is not valid")?;

    let today = Local::now().date_naive();
    let tomorrow = today
        .succ_opt()
        .context("Could not calculate tomorrow's date")?;

    let client = reqwest::blocking::Client::new();
    let forecast = fetch_forecast(&client, today, tomorrow)?;

    let (html, icons) = build_html(&forecast, &codes, today, tomorrow);

    if preview {
        let html = html.replace("src=\"cid:", "src=\"icons_png/");
        std::fs::write("preview.html", html).context("could not write preview.html")?;
        println!("Wrote preview.html");
    } else {
        dotenvy::from_path(ENV_FILE).context("could not read the .env file")?;

        let subject = format!(
            "Weather {}: {:.0}° / {:.0}°, {}% rain",
            today.format("%a %-d %b"),
            forecast.daily.max_temp[0],
            forecast.daily.min_temp[0],
            forecast.daily.max_rain_chance[0],
        );
        send_email(&subject, html, &icons)?;
        println!("Email sent");
    }

    Ok(())
}
