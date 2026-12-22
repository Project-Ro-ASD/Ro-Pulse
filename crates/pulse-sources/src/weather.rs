// SPDX-License-Identifier: GPL-3.0-or-later
//! Hava: `ro-pulse-weather` yardımcısı (bkz. docs/ARCHITECTURE.md §6).
//!
//! Yardımcı KDE'nin hava motorunu kullanır, ro-weather ile aynı konumu (`rorc [Weather] source`) okur, sonucu
//! tek bir JSON nesnesi olarak yazıp kapanır. Pulse onu yalnız hava sayfası açılınca ve önbellek 30 dakikadan
//! eskiyse çalıştırır; arka planda çekim yok. Önbellek `~/.cache/ro-pulse/weather.json`.

use pulse_core::tr;
use std::path::PathBuf;
use std::time::Duration;

use pulse_core::event::{Weather, WeatherDay};
use pulse_core::Event;
use serde::{Deserialize, Serialize};

use crate::{Command, Msg, Sink, log};

const FRESH: u64 = 30 * 60;

#[derive(Deserialize, Serialize)]
struct DayJson {
    day: String,
    icon: String,
    high: Option<f32>,
    low: Option<f32>,
}

#[derive(Deserialize, Serialize)]
struct WeatherJson {
    place: String,
    icon: String,
    condition: String,
    temperature: Option<f32>,
    feels_like: Option<f32>,
    unit: String,
    #[serde(default)]
    days: Vec<DayJson>,
    #[serde(default)]
    credit: String,
    fetched: u64,
}

impl From<WeatherJson> for Weather {
    fn from(w: WeatherJson) -> Self {
        Weather {
            place: w.place,
            icon: w.icon,
            condition: w.condition,
            temperature: w.temperature,
            feels_like: w.feels_like,
            unit: w.unit,
            days: w.days.into_iter().map(|d| WeatherDay { day: d.day, icon: d.icon, high: d.high, low: d.low }).collect(),
            credit: w.credit,
            fetched: w.fetched,
        }
    }
}

pub fn parse(json: &str) -> Result<Weather, String> {
    serde_json::from_str::<WeatherJson>(json).map(Weather::from).map_err(|e| e.to_string())
}

pub fn cache_path() -> Option<PathBuf> {
    crate::mpris::cache_dir().map(|d| d.join("weather.json"))
}

/// Yardımcının yolu: `RO_PULSE_WEATHER`, sonra `/usr/libexec/ro-pulse-weather`, sonra `PATH`.
fn helper() -> PathBuf {
    if let Some(p) = std::env::var_os("RO_PULSE_WEATHER") {
        return p.into();
    }
    let libexec = PathBuf::from("/usr/libexec/ro-pulse-weather");
    if libexec.exists() { libexec } else { PathBuf::from("ro-pulse-weather") }
}

fn fetch() -> Result<String, String> {
    let out = std::process::Command::new(helper()).output().map_err(|e| format!("ro-pulse-weather çalıştırılamadı: {e}"))?;
    match out.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Some(2) => Err(tr("No location chosen. Choose one in System Settings › Appearance & Style › Pulse.").into()),
        _ => Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()).map_err(|e: String| if e.is_empty() { tr("Could not get the weather").into() } else { e }),
    }
}

pub async fn run(sink: Sink, commands: async_channel::Receiver<Command>) {
    while let Ok(cmd) = commands.recv().await {
        if !matches!(cmd, Command::FetchWeather) {
            continue;
        }
        let now = pulse_core::pulse::unix_now();
        if let Some(cached) = cache_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| parse(&t).ok()) {
            if now.saturating_sub(cached.fetched) < FRESH {
                sink(Msg::Event(Event::WeatherLoaded(cached)));
                continue;
            }
            // Eski veri hemen gösterilir, yenisi gelince değişir.
            sink(Msg::Event(Event::WeatherLoaded(cached)));
        }
        let result = blocking::unblock(fetch).await.and_then(|json| parse(&json).map(|w| (json, w)));
        match result {
            Ok((json, w)) => {
                if let Some(p) = cache_path() {
                    let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
                    let _ = std::fs::write(p, json);
                }
                sink(Msg::Event(Event::WeatherLoaded(w)));
            }
            Err(e) => {
                log("hava", &e);
                sink(Msg::Event(Event::WeatherFailed(e)));
            }
        }
        // Art arda açılıp kapanan sayfa yardımcıyı üst üste çalıştırmasın.
        async_io::Timer::after(Duration::from_secs(2)).await;
        while commands.try_recv().is_ok() {}
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_okunur() {
        let w = super::parse(
            r#"{"place":"Ankara","icon":"weather-showers","condition":"Sağanak","temperature":9.0,"feels_like":6.0,"unit":"°C",
               "days":[{"day":"Cum","icon":"weather-clouds","high":10.0,"low":null}],"credit":"BBC Weather","fetched":1797500000}"#,
        )
        .unwrap();
        assert_eq!(w.place, "Ankara");
        assert_eq!(w.days[0].low, None);
    }
}
