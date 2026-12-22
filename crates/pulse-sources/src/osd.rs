// SPDX-License-Identifier: GPL-3.0-or-later
//! Plasma göstergeleri: `org.kde.osdService` çağrılarını izler.
//!
//! Ses (plasma-pa), parlaklık (PowerDevil), klavye düzeni (kded) ve diğerleri göstergeyi
//! `org.kde.plasmashell /org/kde/osdService` üzerinde `org.kde.osdService` yöntemlerini çağırarak açar.
//! Pulse bu çağrıları `BecomeMonitor` ile ayrı bir bağlantıdan dinler; çağrıya karışmaz, Plasma'nın kendi
//! göstergesi de çıkmaya devam eder (ilk aşamada bilerek kabul edildi, bkz. docs/ARCHITECTURE.md §1).
//!
//! Yöntemler plasma-workspace 6.8.4 `shell/osd.h`'den.
//!
//! Parlaklık kaydırıcıları (Kontrol Merkezi, Plasma'nın parlaklık uygulamacığı) parlaklığı
//! `SetBrightnessWithContext(değer, SuppressIndicator, …)` ile değiştirir: gösterge çağrısı hiç yapılmaz. Ses
//! kaydırıcısı ise göstergeyi açar. Tutarlı olsun diye `org.kde.ScreenBrightness` `BrightnessChanged` sinyali
//! de izlenir ve değişikliği bir dış istemci yaptıysa gösterilir. PowerDevil'in kendi değişiklikleri (parlaklık
//! tuşları, boşta karartma) `"(internal)"` kaynağıyla gelir: tuşlar zaten göstergeyi çağırır, karartma
//! gösterilmez.

use pulse_core::tr;
use std::collections::HashMap;

use futures_lite::StreamExt;
use pulse_core::Event;
use zbus::message::Type;

use crate::{Msg, Sink, log};

pub async fn run(sink: Sink) {
    let osd = async {
        if let Err(e) = monitor(&sink).await {
            log("gösterge", format!("osdService izlenemiyor: {e}"));
        }
    };
    let brightness = async {
        if let Err(e) = brightness(&sink).await {
            log("gösterge", format!("ekran parlaklığı izlenemiyor: {e}"));
        }
    };
    futures_lite::future::zip(osd, brightness).await;
}

/// Bir dış istemcinin (kaydırıcı) yaptığı parlaklık değişikliği: PowerDevil göstergeyi bastırdığı için burada.
async fn brightness(sink: &Sink) -> zbus::Result<()> {
    const DEST: &str = "org.kde.ScreenBrightness";
    let conn = zbus::Connection::session().await?;
    let root = zbus::Proxy::new(&conn, DEST, "/org/kde/ScreenBrightness", "org.kde.ScreenBrightness").await?;
    let mut changes = root.receive_signal("BrightnessChanged").await?;
    let mut max: HashMap<String, i32> = HashMap::new();
    while let Some(msg) = changes.next().await {
        // (ekran, değer, kaynak istemci, kaynak bağlamı)
        let Ok((display, value, client, _)) = msg.body().deserialize::<(String, i32, String, String)>() else { continue };
        if !client.starts_with(':') {
            continue;
        }
        let top = match max.get(&display) {
            Some(m) => *m,
            None => {
                let path = format!("/org/kde/ScreenBrightness/{display}");
                let Ok(p) = zbus::Proxy::new(&conn, DEST, path, "org.kde.ScreenBrightness.Display").await else { continue };
                let Ok(m) = p.get_property::<i32>("MaxBrightness").await else { continue };
                max.insert(display, m);
                m
            }
        };
        if top > 0 {
            let pct = (f64::from(value) * 100.0 / f64::from(top)).round() as i32;
            sink(Msg::Event(Event::Brightness(self::pct(pct))));
        }
    }
    Ok(())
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
        Some(Event::OsdText(icon.into(), format!("{name} {}", if on { tr("on") } else { tr("off") })))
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
        "touchpadEnabledChanged" => on_off(tr("Touchpad"), "input-touchpad")?,
        "wwanEnabledChanged" => on_off(tr("Mobile data"), "network-mobile")?,
        "powerProfileChanged" => {
            let (p,) = body.deserialize::<(String,)>().ok()?;
            let name = match p.as_str() {
                "power-saver" => tr("Power saver"),
                "balanced" => tr("Balanced"),
                "performance" => tr("Performance"),
                other => other,
            };
            Event::OsdText("battery-profile-balanced".into(), name.into())
        }
        _ => return None,
    })
}
