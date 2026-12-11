use std::collections::HashMap;

use anyhow::{Context, Result};
use chrono::Timelike;

use crate::email::send_email;
use crate::html::{WeatherCodes, build_html};
use crate::users::User;
use crate::weather_api::{Place, fetch_forecast, find_city};

pub const SEND_HOUR: u32 = 7;
const RUN_EVERY_MINUTES: u32 = 10;

/// How the program was started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    /// Normal cron run: only send to places where it's SEND_HOUR right now.
    Scheduled,
    /// `--now`: send to everyone immediately (for testing).
    Now,
    /// `--preview`: write HTML files instead of sending emails.
    Preview,
}

/// Users who live in the same place, so they can share one forecast.
pub struct Group<'a> {
    pub place: Place,
    pub users: Vec<&'a User>,
}

/// Looks up every user's city and groups users that end up in the same place.
pub fn group_by_place<'a>(client: &reqwest::blocking::Client, users: &'a [User]) -> Vec<Group<'a>> {
    let mut groups: HashMap<u64, Group<'a>> = HashMap::new();

    for user in users {
        match find_city(client, &user.city, user.country.as_deref()) {
            Ok(place) => {
                let group = groups.entry(place.id).or_insert_with(|| Group {
                    place,
                    users: Vec::new(),
                });
                group.users.push(user);
            }
            Err(e) => eprintln!("Skipping {}: {e:#}", user.email),
        }
    }

    groups.into_values().collect()
}

/// Fetches the forecast for one place once, and emails it to everyone there.
pub fn send_group(
    client: &reqwest::blocking::Client,
    codes: &WeatherCodes,
    group: &Group,
    mode: Mode,
) -> Result<()> {
    let place = &group.place;
    let now = place.local_now()?;

    // Only the first run after SEND_HOUR:00 sends, so people get one email, not six.
    let due = now.hour() == SEND_HOUR && now.minute() < RUN_EVERY_MINUTES;
    if mode == Mode::Scheduled && !due {
        return Ok(());
    }

    let today = now.date_naive();
    let tomorrow = today
        .succ_opt()
        .context("Could not calculate tomorrow's date")?;

    let location = format!("{}, {}", place.name, place.country);
    let forecast = fetch_forecast(client, place, today, tomorrow)?;
    let (html, icons) = build_html(&forecast, codes, &location, now.hour(), today, tomorrow);

    if mode == Mode::Preview {
        let file = format!(
            "preview-{}.html",
            place.name.to_lowercase().replace(' ', "-")
        );
        let html = html.replace("src=\"cid:", "src=\"icons_png/");
        std::fs::write(&file, html).with_context(|| format!("could not write {file}"))?;
        println!("Wrote {file} ({location}, {} user(s))", group.users.len());
        return Ok(());
    }

    let subject = format!(
        "Weather {}: {:.0}° / {:.0}°, {}% rain",
        today.format("%a %-d %b"),
        forecast.daily.max_temp[0],
        forecast.daily.min_temp[0],
        forecast.daily.max_rain_chance[0],
    );

    for user in &group.users {
        match send_email(&user.email, &subject, html.clone(), &icons) {
            Ok(()) => println!("Sent to {} ({location})", user.email),
            Err(e) => eprintln!("Failed for {}: {e:#}", user.email),
        }
    }

    Ok(())
}
