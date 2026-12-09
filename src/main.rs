use anyhow::{Context, Result};
use chrono::Local;

mod weather_api;
use weather_api::{fetch_forecast, find_city};

mod email;
use email::send_email;

mod html;
use html::{WeatherCodes, build_html};

const ENV_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/.env");

// The JSON file is copied into the program when it compiles.
const WEATHER_CODES_JSON: &str = include_str!("../weather_codes.json");

fn main() -> Result<()> {
    let client = reqwest::blocking::Client::new();

    println!(
        "=========== Log from {} ===========",
        Local::now().format("%Y-%m-%d %H:%M")
    );

    let preview = std::env::args().any(|arg| arg == "--preview");

    let codes: WeatherCodes =
        serde_json::from_str(WEATHER_CODES_JSON).context("weather_codes.json is not valid")?;

    let today = Local::now().date_naive();
    let tomorrow = today
        .succ_opt()
        .context("Could not calculate tomorrow's date")?;

    dotenvy::from_path(ENV_FILE).context("could not read the .env file")?;

    let country = std::env::var("COUNTRY").ok();
    let city = std::env::var("CITY").context("CITY is not set in .env")?;

    let place = find_city(&client, &city, country.as_deref())?;
    let location = format!("{}, {}", place.name, place.country);
    println!(
        "Forecast for {location} ({}, {})",
        place.latitude, place.longitude
    );

    let forecast = fetch_forecast(&client, &place, today, tomorrow)?;
    let (html, icons) = build_html(&forecast, &codes, &location, today, tomorrow);

    if preview {
        let html = html.replace("src=\"cid:", "src=\"icons_png/");
        std::fs::write("preview.html", html).context("could not write preview.html")?;
        println!("Wrote preview.html");
    } else {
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
