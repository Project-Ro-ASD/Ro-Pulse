// SPDX-License-Identifier: GPL-3.0-or-later
//! Plasma göstergeleri: `org.kde.osdService` çağrılarını izler.
//!
//! Ses (plasma-pa), parlaklık (PowerDevil), klavye düzeni (kded) ve diğerleri göstergeyi
//! `org.kde.plasmashell /org/kde/osdService` üzerinde `org.kde.osdService` yöntemlerini çağırarak açar.
//! Pulse bu çağrıları `BecomeMonitor` ile ayrı bir bağlantıdan dinler; çağrıya karışmaz, Plasma'nın kendi
//! göstergesi de çıkmaya devam eder (ilk aşamada bilerek kabul edildi, bkz. docs/ARCHITECTURE.md §1).
//!
//! Yöntemler plasma-workspace 6.8.4 `shell/osd.h`'den.

use futures_lite::StreamExt;
use pulse_core::Event;
use zbus::message::Type;

use crate::{Msg, Sink, log};

pub async fn run(sink: Sink) {
    if let Err(e) = monitor(&sink).await {
        log("gösterge", format!("osdService izlenemiyor: {e}"));
    }
}

async fn monitor(sink: &Sink) -> zbus::Result<()> {
    // İzleme kipindeki bağlantı başka iş yapamaz; ayrı bağlantı.
    let conn = zbus::connection::Builder::session()?.build().await?;
    let rule = zbus::MatchRule::builder().msg_type(Type::MethodCall).interface("org.kde.osdService")?.build();
    zbus::fdo::MonitoringProxy::new(&conn).await?.become_monitor(&[rule], 0).await?;

    let mut stream = zbus::MessageStream::from(&conn);
    while let Some(msg) = stream.next().await {
        let Ok(msg) = msg else { continue };
        let header = msg.header();
        if header.message_type() != Type::MethodCall
            || header.interface().map(|i| i.as_str()) != Some("org.kde.osdService")
        {
            continue;
        }
        let Some(member) = header.member() else { continue };
        if let Some(ev) = to_event(member.as_str(), &msg) {
            sink(Msg::Event(ev));
        }
    }
    Ok(())
}

fn pct(v: i32) -> u8 {
    v.clamp(0, 100) as u8
}

fn to_event(member: &str, msg: &zbus::Message) -> Option<Event> {
    let body = msg.body();
    let first_int = || -> Option<i32> {
        body.deserialize::<(i32,)>()
            .map(|(v,)| v)
            .or_else(|_| body.deserialize::<(i32, i32)>().map(|(v, _)| v))
            .ok()
    };
    let on_off = |name: &str, icon: &str| -> Option<Event> {
        let (on,) = body.deserialize::<(bool,)>().ok()?;
        Some(Event::OsdText(icon.into(), format!("{name} {}", if on { "açık" } else { "kapalı" })))
    };
    Some(match member {
        "volumeChanged" => Event::Volume(pct(first_int()?)),
        "mediaPlayerVolumeChanged" => {
            let (v, _, _) = body.deserialize::<(i32, String, String)>().ok()?;
            Event::Volume(pct(v))
        }
        "microphoneVolumeChanged" => Event::Microphone(pct(first_int()?)),
        "brightnessChanged" => Event::Brightness(pct(first_int()?)),
        "screenBrightnessChanged" => {
            // (percent, displayId, displayLabel, priority, rect): yalnız ilk alan gerekli.
            let v: i32 = body.deserialize::<zbus::zvariant::Structure>().ok()?.fields().first()?.try_into().ok()?;
            Event::Brightness(pct(v))
        }
        "keyboardBrightnessChanged" => Event::KeyboardBrightness(pct(first_int()?)),
        "kbdLayoutChanged" => Event::KeyboardLayout(body.deserialize::<(String,)>().ok()?.0),
        "showText" => {
            let (icon, text) = body.deserialize::<(String, String)>().ok()?;
            Event::OsdText(icon, text)
        }
        "wifiEnabledChanged" => on_off("Wi-Fi", "network-wireless")?,
        "bluetoothEnabledChanged" => on_off("Bluetooth", "preferences-system-bluetooth")?,
        "touchpadEnabledChanged" => on_off("Dokunmatik yüzey", "input-touchpad")?,
        "wwanEnabledChanged" => on_off("Mobil veri", "network-mobile")?,
        "powerProfileChanged" => {
            let (p,) = body.deserialize::<(String,)>().ok()?;
            let name = match p.as_str() {
                "power-saver" => "Güç tasarrufu",
                "balanced" => "Dengeli",
                "performance" => "Performans",
                other => other,
            };
            Event::OsdText("battery-profile-balanced".into(), name.into())
        }
        _ => return None,
    })
}
