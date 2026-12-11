use anyhow::{Context, Result};
use chrono::Local;

mod email;
mod html;
mod inbox;
mod report;
mod subscriptions;
mod users;
mod weather_api;

use html::WeatherCodes;
use inbox::fetch_requests;
use report::{Mode, group_by_place, send_group};
use subscriptions::apply_requests;
use users::{User, load_users, save_users};

const ENV_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/.env");

// The JSON file is copied into the program when it compiles.
const WEATHER_CODES_JSON: &str = include_str!("../weather_codes.json");

/// Sends an immediate forecast to people who just subscribed or changed city.
fn send_welcome(
    client: &reqwest::blocking::Client,
    codes: &WeatherCodes,
    users: &[User],
    emails: &[String],
) {
    let welcome: Vec<User> = users
        .iter()
        .filter(|user| emails.iter().any(|e| e.eq_ignore_ascii_case(&user.email)))
        .cloned()
        .collect();

    for group in &group_by_place(client, &welcome) {
        if let Err(e) = send_group(client, codes, group, Mode::Now) {
            eprintln!("Welcome forecast failed for {}: {e:#}", group.place.name);
        }
    }
}

fn main() -> Result<()> {
    println!(
        "=========== Log from {} ===========",
        Local::now().format("%Y-%m-%d %H:%M")
    );

    let mode = match std::env::args().nth(1).as_deref() {
        None => Mode::Scheduled,
        Some("--now") => Mode::Now,
        Some("--preview") => Mode::Preview,
        Some(other) => anyhow::bail!("unknown option '{other}' (use --now or --preview)"),
    };

    let codes: WeatherCodes =
        serde_json::from_str(WEATHER_CODES_JSON).context("weather_codes.json is not valid")?;

    dotenvy::from_path(ENV_FILE).context("could not read the .env file")?;

    let client = reqwest::blocking::Client::new();
    let mut users = load_users()?;

    // Handle subscribe / unsubscribe / change-city emails first.
    // (Not in preview mode: a preview shouldn't change anything.)
    if mode != Mode::Preview {
        match fetch_requests() {
            Ok(requests) => {
                println!("{} request(s) in the inbox", requests.len());
                for request in &requests {
                    println!("  {request:?}");
                }
                let changes = apply_requests(&client, &mut users, requests);
                if changes.changed {
                    save_users(&users)?;
                }
                send_welcome(&client, &codes, &users, &changes.welcome);
            }
            Err(e) => eprintln!("Could not check the inbox: {e:#}"),
        }
    }

    let groups = group_by_place(&client, &users);
    println!("{} user(s) in {} place(s)", users.len(), groups.len());

    for group in &groups {
        if let Err(e) = send_group(&client, &codes, group, mode) {
            eprintln!("Failed for {}: {e:#}", group.place.name);
        }
    }

    Ok(())
}
