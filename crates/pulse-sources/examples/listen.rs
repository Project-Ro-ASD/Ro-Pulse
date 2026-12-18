// SPDX-License-Identifier: GPL-3.0-or-later
//! Kaynakları arayüz olmadan çalıştırıp gelen olayları yazar.
//!
//!   cargo run -p pulse-sources --example listen [saniye]

use std::sync::Arc;
use std::time::Duration;

use pulse_core::Modules;
use pulse_sources::{Command, Msg};

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(15);
    let sources = pulse_sources::spawn(
        Modules::default(),
        Arc::new(|m: Msg| match m {
            Msg::Event(e) => println!("olay: {e:?}"),
            Msg::Control(c) => println!("denetim: {c:?}"),
        }),
    );
    std::thread::sleep(Duration::from_millis(500));
    sources.send(Command::FetchWeather);
    std::thread::sleep(Duration::from_secs(secs));
}
