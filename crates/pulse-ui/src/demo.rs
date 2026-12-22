// SPDX-License-Identifier: GPL-3.0-or-later
//! Deneme kipi (`--demo`): KDE olmadan örnek olaylarla adanın tüm durumlarını dolaşır.
//! Parça, bildirim ve pano içerikleri örnektir.

use std::time::Duration;

use pulse_core::event::{Device, DeviceKind, Music, Notification, Playback, Urgency, Weather, WeatherDay};
use pulse_core::Event;
use pulse_sources::{Command, Msg, Sink, Sources};

fn music(playback: Playback, track: usize) -> Music {
    let tracks = [("Gece Vapuru", "Kıyı Orkestrası", 214), ("Poyraz", "Sarnıç Trio", 187), ("Yedi Tepe", "Lodos Kolektif", 241)];
    let (t, a, len) = tracks[track % tracks.len()];
    Music {
        player: "org.mpris.MediaPlayer2.demo".into(),
        identity: "Ro Music".into(),
        desktop_entry: "org.roasd.RoMusic".into(),
        playback,
        title: t.into(),
        artist: a.into(),
        art: std::env::var_os("RO_PULSE_DEMO_ART").map(Into::into),
        length_us: len * 1_000_000,
        position_us: 48_000_000,
        rate: 1.0,
        can_next: true,
        can_previous: true,
        can_seek: true,
    }
}

pub fn spawn(sink: Sink) -> Sources {
    let (sources, commands) = Sources::detached();
    pulse_sources::spawn_control(sink.clone());
    let ev = move |e: Event| sink(Msg::Event(e));
    let ev2 = ev.clone();

    // Komutlara tepki: oynat/duraklat ve parça değiştirme.
    std::thread::spawn(move || {
        let mut playing = true;
        let mut track = 0;
        while let Ok(cmd) = commands.recv_blocking() {
            match cmd {
                Command::PlayPause => playing = !playing,
                Command::Next => track += 1,
                Command::Previous => track += 2,
                Command::FetchWeather => {
                    ev2(Event::WeatherLoaded(Weather {
                        place: "İstanbul".into(),
                        icon: "weather-showers".into(),
                        condition: "Sağanak yağış".into(),
                        temperature: Some(9.0),
                        feels_like: Some(6.0),
                        unit: "°C".into(),
                        days: ["Cum", "Cmt", "Paz", "Pzt"]
                            .iter()
                            .zip(["weather-showers", "weather-clouds", "weather-clear", "weather-few-clouds"])
                            .map(|(d, i)| WeatherDay { day: (*d).into(), icon: i.into(), high: Some(11.0), low: Some(6.0) })
                            .collect(),
                        credit: "Örnek veri".into(),
                        fetched: 0,
                    }));
                    continue;
                }
                _ => continue,
            }
            ev2(Event::MusicChanged(music(if playing { Playback::Playing } else { Playback::Paused }, track)));
        }
    });

    std::thread::spawn(move || {
        let wait = |s: f32| std::thread::sleep(Duration::from_secs_f32(s));
        ev(Event::ClipboardHistory(vec!["Toplantı 14.30, B2 odası".into(), "#3daee9".into()]));
        wait(1.5);
        ev(Event::MusicChanged(music(Playback::Playing, 0)));
        wait(4.0);
        ev(Event::Volume(40));
        wait(0.4);
        ev(Event::Volume(48));
        wait(3.5);
        ev(Event::Notified(Notification {
            id: 1,
            app: "Ro Store".into(),
            icon: "system-software-update".into(),
            summary: "Güncellemeler hazır".into(),
            body: "12 paket indirildi. Yeniden başlatınca kurulacak.".into(),
            actions: vec![("restart".into(), "Yeniden başlat".into()), ("later".into(), "Sonra".into())],
            urgency: Urgency::Normal,
            time: pulse_core::pulse::unix_now(),
        }));
        wait(6.0);
        ev(Event::ClipboardHistory(vec!["sudo dnf install ro-pulse".into(), "Toplantı 14.30, B2 odası".into(), "#3daee9".into()]));
        wait(3.0);
        ev(Event::DeviceConnected(Device { name: "Ro Kulaklık".into(), kind: DeviceKind::Headphones, battery: Some(82) }));
        wait(3.5);
        ev(Event::KeyboardLayout("Türkçe (Q)".into()));
        wait(2.5);
        ev(Event::Brightness(70));
        wait(2.5);
        ev(Event::Microphone(0));
    });

    sources
}
