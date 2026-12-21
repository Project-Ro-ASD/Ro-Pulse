// SPDX-License-Identifier: GPL-3.0-or-later
//! Panellerin dışında kalan alan: plasmashell'in `StrutManager` arayüzü.
//!
//! KWin adayı panellerin dışına yerleştirir ama Wayland istemcisi yüzeyinin nereye konduğunu bilemez; sürüklerken
//! imlecin masaüstündeki yeri bu alandan hesaplanır. plasmashell yoksa ekranın tamamı sayılır.

use pulse_core::Rect;

use crate::{Msg, Sink};

const SHELL: &str = "org.kde.plasmashell";

pub async fn query(conn: zbus::Connection, sink: Sink, names: Vec<String>) {
    // Çağrı plasmashell'i başlatmasın.
    let Ok(dbus) = zbus::fdo::DBusProxy::new(&conn).await else { return };
    if !dbus.name_has_owner(zbus::names::BusName::from_static_str(SHELL).expect("geçerli ad")).await.unwrap_or(false) {
        return;
    }
    let mut areas = Vec::new();
    for name in names {
        let reply = conn
            .call_method(Some(SHELL), "/StrutManager", Some("org.kde.PlasmaShell.StrutManager"), "availableScreenRect", &(name.as_str(),))
            .await;
        if let Ok((x, y, w, h)) = reply.and_then(|r| r.body().deserialize::<(i32, i32, i32, i32)>()) {
            if w > 0 && h > 0 {
                areas.push((name, Rect::new(x as f32, y as f32, w as f32, h as f32)));
            }
        }
    }
    sink(Msg::Areas(areas));
}
