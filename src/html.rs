use chrono::NaiveDate;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

use crate::weather_api::Forecast;

// One entry of weather_codes.json.
#[derive(Debug, Deserialize)]
pub struct WeatherCode {
    description: String,
    day: String,
    night: String,
}

// Weather code (0, 1, 2, ...) -> its description and icons.
pub type WeatherCodes = HashMap<u8, WeatherCode>;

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
pub fn build_html(
    forecast: &Forecast,
    codes: &WeatherCodes,
    location: &str,
    start_hour: u32,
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
  <div style="font-size:15px;opacity:0.85">{location} · {date}</div>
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

    // ---- One row per hour, from start_hour today to start_hour tomorrow ----
    let start = format!("{today}T{start_hour:02}:00");
    let end = format!("{tomorrow}T{start_hour:02}:00");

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
