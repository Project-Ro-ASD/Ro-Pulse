// SPDX-License-Identifier: GPL-3.0-or-later
//! Bluetooth: BlueZ (sistem veri yolu, `org.bluez`).
//!
//! Yalnız ses cihazları (kulaklık, hoparlör) gösterilir; fare ve klavye gösterilmez. Açılışta zaten bağlı
//! olan cihazlar için gösterge çıkmaz: yalnız `Device1.Connected` false → true geçişinde.

use pulse_core::tr;
use std::collections::HashMap;

use pulse_core::event::{Device, DeviceKind};
use pulse_core::Event;
use zbus::fdo::PropertiesProxy;
use zbus::message::Type;
use zbus::names::InterfaceName;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{MatchRule, MessageStream};

use crate::{Msg, Sink, log};

pub async fn run(sink: Sink) {
    if let Err(e) = run_inner(sink).await {
        log("bluetooth", e);
    }
}

fn kind(icon: &str) -> Option<DeviceKind> {
    match icon {
        "audio-headset" | "audio-headphones" => Some(DeviceKind::Headphones),
        "audio-card" | "audio-speakers" => Some(DeviceKind::Speaker),
        _ => None,
    }
}

async fn run_inner(sink: Sink) -> zbus::Result<()> {
    let conn = zbus::Connection::system().await?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.bluez")?
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .path_namespace("/org/bluez")?
        .build();
    let stream = MessageStream::for_match_rule(rule, &conn, Some(32)).await?;
    let (tx, rx) = async_channel::unbounded();
    crate::pump(stream, tx, follow(conn, sink, rx)).await
}

async fn follow(conn: zbus::Connection, sink: Sink, signals: async_channel::Receiver<zbus::Result<zbus::Message>>) -> zbus::Result<()> {
    while let Ok(msg) = signals.recv().await {
        let Ok(msg) = msg else { continue };
        let Some(path) = msg.header().path().map(|p| OwnedObjectPath::from(p.to_owned())) else { continue };
        let Ok((iface, changed, _)) = msg.body().deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>() else {
            continue;
        };
        match iface.as_str() {
            "org.bluez.Device1" => {
                let connected = changed.get("Connected").and_then(|v| bool::try_from(v).ok());
                if connected != Some(true) {
                    continue;
                }
                let props = PropertiesProxy::builder(&conn).destination("org.bluez")?.path(path.clone())?.build().await?;
                let dev = props.get_all(InterfaceName::from_static_str_unchecked("org.bluez.Device1")).await.unwrap_or_default();
                let icon = dev.get("Icon").and_then(|v| <&str>::try_from(v).ok()).unwrap_or("");
                let Some(kind) = kind(icon) else { continue };
                let name = dev
                    .get("Alias")
                    .or_else(|| dev.get("Name"))
                    .and_then(|v| <&str>::try_from(v).ok())
                    .unwrap_or(tr("Bluetooth device"))
                    .to_owned();
                let battery = props
                    .get(InterfaceName::from_static_str_unchecked("org.bluez.Battery1"), "Percentage")
                    .await
                    .ok()
                    .and_then(|v| u8::try_from(v).ok());
                sink(Msg::Event(Event::DeviceConnected(Device { name, kind, battery })));
            }
            "org.bluez.Battery1" => {
                let Some(pct) = changed.get("Percentage").and_then(|v| u8::try_from(v).ok()) else { continue };
                let props = PropertiesProxy::builder(&conn).destination("org.bluez")?.path(path)?.build().await?;
                if let Ok(v) = props.get(InterfaceName::from_static_str_unchecked("org.bluez.Device1"), "Alias").await {
                    if let Ok(name) = String::try_from(v) {
                        sink(Msg::Event(Event::DeviceBattery(name, pct)));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
