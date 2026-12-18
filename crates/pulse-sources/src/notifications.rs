// SPDX-License-Identifier: GPL-3.0-or-later
//! Bildirimler: Plasma bildirim sunucusunun izleyici arayüzü.
//!
//! Plasma'nın sunucusu (libnotificationmanager) kayıtlı izleyicilere her bildirimi
//! `org.kde.NotificationWatcher.Notify` ile, geri çekilmeleri `CloseNotification` ile iletir
//! (plasma-workspace 6.8.4 `libnotificationmanager/server_p.cpp`). Pulse `/NotificationWatcher` nesnesini
//! yayımlar ve `org.kde.NotificationManager.RegisterWatcher` ile kaydolur. Eylemler
//! `org.kde.NotificationManager.InvokeAction` ile tetiklenir.
//!
//! Kullanıcının başka yerde kapattığı bildirimler `org.freedesktop.Notifications.NotificationClosed`
//! sinyalinden, "Rahatsız etme" durumu sunucunun `Inhibited` özelliğinden izlenir.

use std::collections::HashMap;

use futures_lite::StreamExt;
use pulse_core::event::{Notification, Urgency};
use pulse_core::Event;
use zbus::zvariant::OwnedValue;
use zbus::{interface, Proxy};

use crate::{Command, Msg, Sink, log};

const DEST: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

struct Watcher {
    sink: Sink,
}

#[interface(name = "org.kde.NotificationWatcher")]
impl Watcher {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        id: u32,
        app_name: String,
        _replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        _timeout: i32,
    ) {
        let urgency = hints
            .get("urgency")
            .and_then(|v| u8::try_from(v).ok())
            .map(|u| match u {
                0 => Urgency::Low,
                2 => Urgency::Critical,
                _ => Urgency::Normal,
            })
            .unwrap_or(Urgency::Normal);
        let icon = if app_icon.is_empty() {
            hints.get("desktop-entry").and_then(|v| String::try_from(v.clone()).ok()).unwrap_or_default()
        } else {
            app_icon
        };
        let n = Notification {
            id,
            app: app_name,
            icon,
            summary: strip_markup(&summary),
            body: strip_markup(&body),
            actions: actions.chunks(2).filter_map(|c| Some((c.first()?.clone(), c.get(1)?.clone()))).collect(),
            urgency,
            time: pulse_core::pulse::unix_now(),
        };
        (self.sink)(Msg::Event(Event::Notified(n)));
    }

    fn close_notification(&self, id: u32) {
        (self.sink)(Msg::Event(Event::NotificationClosed(id)));
    }
}

/// Gövde biçimlemesini (`<b>`, `<a href>`…) ve temel varlıkları temizler.
fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub async fn run(conn: zbus::Connection, sink: Sink, commands: async_channel::Receiver<Command>) {
    if let Err(e) = conn.object_server().at("/NotificationWatcher", Watcher { sink: sink.clone() }).await {
        log("bildirim", format!("/NotificationWatcher yayımlanamadı: {e}"));
        return;
    }
    if let Err(e) = crate::wait_for_name(&conn, DEST).await {
        log("bildirim", e);
        return;
    }
    let manager = match Proxy::new(&conn, DEST, PATH, "org.kde.NotificationManager").await {
        Ok(p) => p,
        Err(e) => {
            log("bildirim", e);
            return;
        }
    };
    if let Err(e) = manager.call_method("RegisterWatcher", &()).await {
        log("bildirim", format!("Plasma bildirim sunucusuna izleyici olarak kaydolunamadı: {e}"));
    }
    let notifications = Proxy::new(&conn, DEST, PATH, "org.freedesktop.Notifications").await.ok();

    // Plasma yeniden başlarsa izleyici kaydı kaybolur: yeni sahibe yeniden kaydol.
    let reregister = {
        let conn = conn.clone();
        async move {
            let Ok(dbus) = zbus::fdo::DBusProxy::new(&conn).await else { return };
            let Ok(mut changes) = dbus.receive_name_owner_changed_with_args(&[(0, DEST)]).await else { return };
            while let Some(sig) = changes.next().await {
                if sig.args().is_ok_and(|a| a.new_owner().is_some()) {
                    if let Ok(m) = Proxy::new(&conn, DEST, PATH, "org.kde.NotificationManager").await {
                        if let Err(e) = m.call_method("RegisterWatcher", &()).await {
                            log("bildirim", format!("yeniden kayıt olmadı: {e}"));
                        }
                    }
                }
            }
        }
    };

    // Kapanan bildirimler.
    let closed = {
        let conn = conn.clone();
        let sink = sink.clone();
        async move {
            let Ok(p) = Proxy::new(&conn, DEST, PATH, DEST).await else { return };
            let Ok(mut s) = p.receive_signal("NotificationClosed").await else { return };
            while let Some(m) = s.next().await {
                if let Ok((id, _reason)) = m.body().deserialize::<(u32, u32)>() {
                    sink(Msg::Event(Event::NotificationClosed(id)));
                }
            }
        }
    };

    // "Rahatsız etme" (KDE uzantısı: Inhibited özelliği).
    let dnd = {
        let conn = conn.clone();
        let sink = sink.clone();
        async move {
            let Ok(props) = zbus::fdo::PropertiesProxy::builder(&conn).destination(DEST).and_then(|b| b.path(PATH)) else { return };
            let Ok(props) = props.build().await else { return };
            let iface = zbus::names::InterfaceName::from_static_str_unchecked(DEST);
            if let Ok(v) = props.get(iface.clone(), "Inhibited").await {
                if let Ok(b) = bool::try_from(v) {
                    sink(Msg::Event(Event::DoNotDisturb(b)));
                }
            }
            let Ok(mut s) = props.receive_properties_changed().await else { return };
            while let Some(sig) = s.next().await {
                let Ok(args) = sig.args() else { continue };
                if let Some(v) = args.changed_properties().get("Inhibited") {
                    if let Ok(b) = bool::try_from(v) {
                        sink(Msg::Event(Event::DoNotDisturb(b)));
                    }
                }
            }
        }
    };

    let cmds = async {
        let mut cookie: Option<u32> = None;
        while let Ok(cmd) = commands.recv().await {
            let r = match cmd {
                Command::InvokeAction(id, key) => manager.call_method("InvokeAction", &(id, key.as_str())).await.map(|_| ()),
                Command::CloseNotification(id) => match &notifications {
                    Some(n) => n.call_method("CloseNotification", &(id,)).await.map(|_| ()),
                    None => Ok(()),
                },
                Command::SetDoNotDisturb(true) if cookie.is_none() => match &notifications {
                    Some(n) => {
                        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
                        n.call::<_, _, u32>("Inhibit", &("org.ro.pulse", "Ro Pulse", hints)).await.map(|c| {
                            cookie = Some(c);
                        })
                    }
                    None => Ok(()),
                },
                Command::SetDoNotDisturb(false) => match (&notifications, cookie.take()) {
                    (Some(n), Some(c)) => n.call_method("UnInhibit", &(c,)).await.map(|_| ()),
                    _ => Ok(()),
                },
                _ => Ok(()),
            };
            if let Err(e) = r {
                log("bildirim", e);
            }
        }
    };

    futures_lite::future::zip(futures_lite::future::zip(closed, dnd), futures_lite::future::zip(cmds, reregister)).await;
}

#[cfg(test)]
mod tests {
    #[test]
    fn bicimleme_temizlenir() {
        assert_eq!(super::strip_markup("<b>12</b> paket &amp; <a href=\"x\">bağlantı</a>"), "12 paket & bağlantı");
    }
}
