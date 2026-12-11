use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::Deserialize;

const API_URL: &str = "https://api.open-meteo.com/v1/forecast";
const GEOCODING_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";

#[derive(Debug, Deserialize)]
struct GeocodingResponse {
    #[serde(default)]
    results: Vec<Place>,
}

#[derive(Debug, Deserialize)]
pub struct Place {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    timezone: String,
}

impl Place {
    /// The current date and time at this place.
    pub fn local_now(&self) -> Result<DateTime<Tz>> {
        let tz: Tz = self
            .timezone
            .parse()
            .with_context(|| format!("unknown time zone '{}'", self.timezone))?;
        Ok(Utc::now().with_timezone(&tz))
    }
}

#[derive(Debug, Deserialize)]
pub struct Forecast {
    pub daily: Daily,
    pub hourly: Hourly,
}

#[derive(Debug, Deserialize)]
pub struct Daily {
    #[serde(rename = "temperature_2m_max")]
    pub max_temp: Vec<f32>,
    #[serde(rename = "temperature_2m_min")]
    pub min_temp: Vec<f32>,
    pub weather_code: Vec<u8>,
    #[serde(rename = "precipitation_probability_max")]
    pub max_rain_chance: Vec<u8>,
}

#[derive(Debug, Deserialize)]
pub struct Hourly {
    pub time: Vec<String>,
    #[serde(rename = "temperature_2m")]
    pub temp: Vec<f32>,
    #[serde(rename = "precipitation_probability")]
    pub rain_chance: Vec<u8>,
    pub weather_code: Vec<u8>,
    pub is_day: Vec<u8>,
}

pub fn find_city(
    client: &reqwest::blocking::Client,
    city: &str,
    country: Option<&str>,
) -> Result<Place> {
    let mut request =
        client
            .get(GEOCODING_URL)
            .query(&[("name", city), ("count", "1"), ("language", "en")]);

    if let Some(code) = country {
        request = request.query(&[("countryCode", code)]);
    }

    let response: GeocodingResponse = request
        .send()
        .context("Could not reach the geocoding API")?
        .error_for_status()
        .context("The geocoding API rejected the request")?
        .json()
        .context("Could not parse the geocoding JSON")?;

    response
        .results
        .into_iter()
        .next()
        .with_context(|| format!("No place called '{city}' was found"))
}

pub fn fetch_forecast(
    client: &reqwest::blocking::Client,
    place: &Place,
    today: NaiveDate,
    tomorrow: NaiveDate,
) -> Result<Forecast> {
    let start_date = today.to_string();
    let end_date = tomorrow.to_string();

    let response = client
        .get(API_URL)
        .query(&[
            ("latitude", place.latitude.to_string().as_str()),
            ("longitude", place.longitude.to_string().as_str()),
            (
                "hourly",
                "temperature_2m,precipitation_probability,weather_code,is_day",
            ),
            (
                "daily",
                "temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max",
            ),
            ("timezone", &place.timezone),
            ("start_date", &start_date),
            ("end_date", &end_date),
        ])
        .send()
        .context("Could not reach Open-Meteo")?
        .error_for_status()
        .context("Open-Meteo rejected the request")?;

    response.json().context("Could not parse the forecast JSON")
}
