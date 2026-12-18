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
//! ```

use pulse_core::{Event, Page};
use zbus::interface;

use crate::{Control, Msg, Sink, log};

struct Service {
    sink: Sink,
}

#[interface(name = "org.ro.Pulse")]
impl Service {
    fn reload(&self) {
        (self.sink)(Msg::Control(Control::Reload));
    }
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
    if let Err(e) = conn.object_server().at("/org/ro/Pulse", Service { sink }).await {
        log("dbus", format!("/org/ro/Pulse yayımlanamadı: {e}"));
        return;
    }
    if let Err(e) = conn.request_name("org.ro.Pulse").await {
        log("dbus", format!("org.ro.Pulse adı alınamadı (başka bir Pulse çalışıyor olabilir): {e}"));
    }
}
