use crate::email::send_text_email;
use crate::inbox::Request;
use crate::users::{User, remove_user, set_city};
use crate::weather_api::find_city;

/// What apply_requests changed.
pub struct Changes {
    /// Something changed, so users.json must be saved.
    pub changed: bool,
    /// People who subscribed or changed city: they get a forecast right away.
    pub welcome: Vec<String>,
}

/// Applies email requests to the user list and sends unsubscribe confirmations.
pub fn apply_requests(
    client: &reqwest::blocking::Client,
    users: &mut Vec<User>,
    requests: Vec<Request>,
) -> Changes {
    let mut changes = Changes {
        changed: false,
        welcome: Vec::new(),
    };

    for request in requests {
        match request {
            Request::SetCity {
                email,
                city,
                country,
            } => match find_city(client, &city, country.as_deref()) {
                Ok(place) => {
                    println!("{email} -> {}, {}", place.name, place.country);
                    set_city(users, &email, city, country);
                    changes.changed = true;
                    changes.welcome.push(email);
                }
                Err(e) => eprintln!("Ignored request from {email}: {e:#}"),
            },
            Request::Unsubscribe { email } => {
                if remove_user(users, &email) {
                    println!("{email} unsubscribed");
                    changes.changed = true;
                    confirm_unsubscribe(&email);
                } else {
                    eprintln!("{email} asked to unsubscribe but isn't on the list");
                }
            }
        }
    }

    changes
}

fn confirm_unsubscribe(email: &str) {
    let text = "You're unsubscribed and won't receive the daily weather forecast anymore.\n\n\
                Changed your mind? Send an email to this address with the subject\n\
                \"subscribe <your city>\", for example \"subscribe Lisbon, PT\".";

    if let Err(e) = send_text_email(email, "You're unsubscribed from the daily weather", text) {
        eprintln!("Could not send the unsubscribe confirmation to {email}: {e:#}");
    }
}
