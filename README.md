<div align="center">

<img src="icons_png/partly-cloudy-day.png" width="110" alt="Weather Rust logo">

# Weather Rust

**A daily weather forecast in your inbox, powered by Rust.**

Every morning at 9am a Raspberry Pi fetches the forecast for the next 24 hours
and emails it to you as a clean, phone-friendly, widget-style report.

[![Rust](https://img.shields.io/badge/Rust-2024_edition-CE422B?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Open-Meteo](https://img.shields.io/badge/Data-Open--Meteo-1A73E8?style=for-the-badge)](https://open-meteo.com)
[![Gmail](https://img.shields.io/badge/Delivery-Gmail_SMTP-EA4335?style=for-the-badge&logo=gmail&logoColor=white)](#4-gmail-setup)
[![Raspberry Pi](https://img.shields.io/badge/Runs_on-Raspberry_Pi-A22846?style=for-the-badge&logo=raspberrypi&logoColor=white)](#5-schedule-it-with-cron)

</div>

---

<table>
<tr>
<td width="48%" valign="top">

<img src="docs/preview.png" alt="Screenshot of the forecast email">

</td>
<td width="52%" valign="top">

### ✨ Features

- 🌅 **9am → 9am forecast**: the next 24 hours, hour by hour
- 📊 **Daily summary card** with the high and low temperature, the main condition and the chance of rain
- 🕐 **Hourly rows** with temperature, chance of rain and an icon
- 🌙 **Day and night icons** chosen from Open-Meteo's `is_day` flag
- 🎨 **Meteocons illustrations** embedded in the email itself, so no external image hosting is needed
- 📱 **Phone-first layout**: a single column with no squashed tables
- 🗺️ **Weather codes defined in JSON**, so you can change an icon without touching Rust
- 👀 **Preview mode** that renders the email in your browser without sending anything
- 🔐 **No secrets in code**: Gmail credentials live in a git-ignored `.env`
- 🆓 **100% free**, with no API keys, paid services or extra phone apps

</td>
</tr>
</table>

---

## 🔍 How it works

```mermaid
flowchart LR
    A["⏰ cron<br/>09:00 daily"] --> B["🦀 weather-rust"]
    B -->|"HTTP + JSON"| C["☁️ Open-Meteo API"]
    C -->|"hourly + daily forecast"| B
    B --> D["🧩 Build HTML<br/>+ pick icons"]
    D --> E["📧 Gmail SMTP"]
    E --> F["📱 Your inbox"]
```

1. **Fetch**: one request to [Open-Meteo](https://open-meteo.com) returns today's and tomorrow's hourly and daily data.
2. **Filter**: only the hours from 09:00 today to 09:00 tomorrow are kept.
3. **Describe**: each WMO weather code is looked up in [`weather_codes.json`](weather_codes.json) to get a description plus a day and a night icon.
4. **Render**: the program builds a phone-friendly HTML email and collects the set of icons it used.
5. **Send**: [`lettre`](https://docs.rs/lettre) sends a `multipart/related` email through Gmail, with only the icons that are needed attached inline (`cid:` images).

## 🧰 Tech stack

| Crate | Used for |
|---|---|
| [`reqwest`](https://docs.rs/reqwest) | HTTP requests to the Open-Meteo API (blocking client) |
| [`serde`](https://serde.rs) + [`serde_json`](https://docs.rs/serde_json) | Turning API responses and `weather_codes.json` into Rust structs |
| [`chrono`](https://docs.rs/chrono) | Dates: "today 09:00", "tomorrow 09:00", nicely formatted headers |
| [`lettre`](https://docs.rs/lettre) | Building and sending the HTML email over SMTP |
| [`anyhow`](https://docs.rs/anyhow) | Error handling with readable, layered error messages |
| [`dotenvy`](https://docs.rs/dotenvy) | Loading credentials from a `.env` file |
| [`resvg`](https://docs.rs/resvg) | Converting the SVG icons to PNG (Gmail can't show SVG) |

## 📁 Project structure

```
weather-rust/
├── src/
│   ├── main.rs               # fetch → build HTML → send email
│   └── bin/
│       └── convert_icons.rs  # one-off tool: SVG icons → 128px PNGs
├── icons/                    # source SVGs (Meteocons, MIT) + LICENSE
├── icons_png/                # PNGs embedded in the email
├── weather_codes.json        # WMO code → description + day/night icon
├── docs/preview.png          # screenshot used in this README
└── .env                      # your Gmail credentials (git-ignored)
```

---

## 🚀 Getting started

### Prerequisites

- [Rust](https://rustup.rs) (stable)
- A Gmail account with **2-Step Verification** turned on
- On Debian or Raspberry Pi OS: `sudo apt install build-essential pkg-config libssl-dev`

### 1. Clone and build

```bash
git clone https://github.com/dark66jedi/Weather-Rust.git weather-rust
cd weather-rust
cargo build --release
```

### 2. Choose your location

The location is currently set in [`src/main.rs`](src/main.rs). Change these three things:

- `LOCATION`: the name shown in the email header
- `latitude` / `longitude` in `fetch_forecast`
- `timezone` in `fetch_forecast` (e.g. `Europe/Lisbon`)

### 3. Preview it

```bash
cargo run -- --preview
```

This writes `preview.html`. Open it in a browser to see exactly what the email will look like. No credentials are needed.

### 4. Gmail setup

1. Create an **App Password** at [myaccount.google.com/apppasswords](https://myaccount.google.com/apppasswords) (remove the spaces).
2. Create a `.env` file in the project folder:

```env
GMAIL_ADDRESS=you@gmail.com
GMAIL_APP_PASSWORD=abcdabcdabcdabcd
RECEIVER_ADDRESS=you@gmail.com
```

3. Send a test email:

```bash
cargo run --release
```

> [!IMPORTANT]
> `.env` is listed in `.gitignore`. Never commit it: an App Password gives full access to send mail as you.

### 5. Schedule it with cron

```bash
crontab -e
```

```cron
0 9 * * * /path/to/weather-rust/target/release/weather-rust >> /path/to/weather-rust/weather.log 2>&1
```

> [!NOTE]
> `weather_codes.json` and the project paths are built into the program at compile time.
> After changing code or JSON, run `cargo build --release` again so cron picks up the new version.

---

## 🎨 Customising icons

Every weather code maps to a day and a night icon in [`weather_codes.json`](weather_codes.json):

```json
"61": { "description": "Slight rain", "day": "partly-cloudy-day-rain", "night": "partly-cloudy-night-rain" }
```

To use a different [Meteocons](https://meteocons.com) icon, put its SVG in `icons/`, convert it, and update the JSON:

```bash
cargo run --release --bin convert_icons -- icons icons_png
cargo build --release
```

## Ideas for later

- [ ] Move the location into `.env` or a config file
- [ ] Unit tests for the weather-code lookup and the 9am → 9am filter
- [ ] Rain-chance colours that get darker as the chance increases

## Credits

- Weather data by **[Open-Meteo.com](https://open-meteo.com)** ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/))
- Weather icons: **[Meteocons](https://github.com/basmilius/meteocons)** by Bas Milius ([MIT](icons/LICENSE))

<div align="center">

<sub>Made with 🦀 and ☕ on a Raspberry Pi</sub>

</div>
