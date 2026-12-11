use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const USERS_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/users.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub email: String,
    pub city: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

pub fn load_users() -> Result<Vec<User>> {
    match std::fs::read_to_string(USERS_FILE) {
        Ok(text) => serde_json::from_str(&text).context("users.json is not valid"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).context("could not read users.json"),
    }
}

/// Saves the users. Writes to a temporary file first and then renames it,
/// so a crash halfway through can never leave a half-written users.json.
pub fn save_users(users: &[User]) -> Result<()> {
    let json = serde_json::to_string_pretty(users).context("could not convert users to JSON")?;
    let temp = format!("{USERS_FILE}.tmp");
    std::fs::write(&temp, json + "\n").context("could not write users.json.tmp")?;
    std::fs::rename(&temp, USERS_FILE).context("could not replace users.json")?;
    Ok(())
}

/// Changes a user's city, or adds them if they're new.
pub fn set_city(users: &mut Vec<User>, email: &str, city: String, country: Option<String>) {
    match users
        .iter_mut()
        .find(|user| user.email.eq_ignore_ascii_case(email))
    {
        Some(user) => {
            user.city = city;
            user.country = country;
        }
        None => users.push(User {
            email: email.to_string(),
            city,
            country,
        }),
    }
}

/// Removes a user. Returns true if they were on the list.
pub fn remove_user(users: &mut Vec<User>, email: &str) -> bool {
    let before = users.len();
    users.retain(|user| !user.email.eq_ignore_ascii_case(email));
    users.len() != before
}
