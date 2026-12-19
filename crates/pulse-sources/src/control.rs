// SPDX-License-Identifier: GPL-3.0-or-later
//! `org.ro.Pulse` D-Bus servisi: Sistem Ayarları sayfası, KWin betiği ve kısayollar buradan konuşur.
//!
//! ```text
//! servis  org.ro.Pulse
//! nesne   /org/ro/Pulse
//! arayüz  org.ro.Pulse
//!   Reload()            ro-pulserc yeniden okunur
//!   Toggle() Open() Close()
//!   OpenPage(s)         music | notifications | weather | clipboard | timer
//!   SetCovered(b)       etkin pencere ekranı kaplıyor mu (KWin betiği yedek yolu)
//!   Placement() → a{ss} Kontrol Merkezi ile paylaşılan özelliklerin yeri (docs/PLACEMENT.md)
//!   sinyal PlacementChanged(a{ss})
//! ```

use std::collections::HashMap;
use std::sync::Mutex;

use pulse_core::{Config, Event, Page, Placement};
use zbus::interface;
use zbus::object_server::SignalEmitter;

use crate::{Control, Msg, Sink, log};

struct Service {
    sink: Sink,
    placement: Mutex<Placement>,
}

fn placement_map(p: &Placement) -> HashMap<String, String> {
    p.entries().iter().map(|(k, v)| ((*k).to_owned(), v.key().to_owned())).collect()
}

#[interface(name = "org.ro.Pulse")]
impl Service {
    async fn reload(&self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        (self.sink)(Msg::Control(Control::Reload));
        let config = Config::load();
        if !config.enabled {
            return;
        }
        let new = config.placement;
        let changed = {
            let mut cur = self.placement.lock().unwrap();
            let changed = *cur != new;
            *cur = new;
            changed
        };
        if changed {
            crate::plasma_osd::apply(new.osd);
            if let Err(e) = Self::placement_changed(&emitter, placement_map(&new)).await {
                log("dbus", format!("PlacementChanged yayılamadı: {e}"));
            }
        }
    }
    /// {"notifications", "music", "clipboard", "osd"} → "pulse" | "system" | "both"
    fn placement(&self) -> HashMap<String, String> {
        placement_map(&self.placement.lock().unwrap())
    }
    #[zbus(signal)]
    async fn placement_changed(emitter: &SignalEmitter<'_>, placement: HashMap<String, String>) -> zbus::Result<()>;
    fn toggle(&self) {
        (self.sink)(Msg::Control(Control::Toggle));
    }
    fn open(&self) {
        (self.sink)(Msg::Control(Control::Open));
    }
    /// "music", "notifications", "weather", "clipboard", "timer"
    fn open_page(&self, page: &str) -> zbus::fdo::Result<()> {
        let page = match page {
            "music" => Page::Music,
            "notifications" => Page::Notifications,
            "weather" => Page::Weather,
            "clipboard" => Page::Clipboard,
            "timer" => Page::Timer,
            other => return Err(zbus::fdo::Error::InvalidArgs(format!("bilinmeyen sayfa: {other}"))),
        };
        (self.sink)(Msg::Control(Control::OpenPage(page)));
        Ok(())
    }
    fn close(&self) {
        (self.sink)(Msg::Control(Control::Close));
    }
    fn set_covered(&self, covered: bool) {
        (self.sink)(Msg::Event(Event::Covered(covered)));
    }
}

pub async fn serve(conn: zbus::Connection, sink: Sink) {
    let placement = Mutex::new(Config::load().placement);
    if let Err(e) = conn.object_server().at("/org/ro/Pulse", Service { sink, placement }).await {
        log("dbus", format!("/org/ro/Pulse yayımlanamadı: {e}"));
        return;
    }
    // Kuyruklu istek: ad başka birindeyse (eski Pulse kapanıyor, deneme servisi) o bırakınca ad bize geçer.
    // Boş bayrak gerekir: zbus'ın varsayılanı DoNotQueue içerir.
    match conn.request_name_with_flags("org.ro.Pulse", enumflags2::BitFlags::empty()).await {
        Ok(zbus::fdo::RequestNameReply::InQueue) => {
            log("dbus", "org.ro.Pulse adı başkasında; sıraya girildi, bırakılınca alınacak");
        }
        Ok(_) => {}
        Err(e) => log("dbus", format!("org.ro.Pulse adı istenemedi: {e}")),
    }
}
