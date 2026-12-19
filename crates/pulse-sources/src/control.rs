// SPDX-License-Identifier: GPL-3.0-or-later
//! `org.ro.Pulse` D-Bus servisi: Sistem Ayarları sayfası, KWin betiği, kısayollar, Kontrol Merkezi ve kilit
//! ekranı buradan konuşur.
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
//!
//!   Durum (docs/STATE.md): salt okunur özellikler View, Page, Visible, Locked, Music, Volume, Microphone,
//!   Brightness, KeyboardBrightness, Layout, OsdText, Timer, Notifications, Device, Style;
//!   Snapshot() → a{sv}, sinyal StateChanged(a{sv});
//!   PlayPause() Next() Previous() TimerToggle() DismissPopup()
//! ```

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_lite::StreamExt;
use pulse_core::snapshot::{page_name, view_name};
use pulse_core::{Config, DeviceKind, Event, MusicState, Page, Placement, Playback, Snapshot, Urgency, View};
use zbus::interface;
use zbus::names::InterfaceName;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Str, Value};

use crate::{Control, Msg, Sink, log, state};

const PATH: &str = "/org/ro/Pulse";
const IFACE: &str = "org.ro.Pulse";

type Dict = HashMap<String, OwnedValue>;

/// Ekran kilitli ya da kilitleniyor.
static LOCKED: AtomicBool = AtomicBool::new(false);

fn locked() -> bool {
    LOCKED.load(Ordering::Relaxed)
}

struct Service {
    sink: Sink,
    placement: Mutex<Placement>,
}

fn placement_map(p: &Placement) -> HashMap<String, String> {
    p.entries().iter().map(|(k, v)| ((*k).to_owned(), v.key().to_owned())).collect()
}

// ---------- durumun D-Bus biçimi (docs/STATE.md) ----------

fn s(v: impl Into<String>) -> OwnedValue {
    Str::from(v.into()).into()
}

fn playback_name(p: Playback) -> &'static str {
    match p {
        Playback::Playing => "playing",
        Playback::Paused => "paused",
        Playback::Stopped => "stopped",
    }
}

fn music_dict(m: Option<&MusicState>) -> Dict {
    let Some(m) = m else { return Dict::new() };
    Dict::from([
        ("identity".into(), s(&m.identity)),
        ("title".into(), s(&m.title)),
        ("artist".into(), s(&m.artist)),
        ("art".into(), s(&m.art)),
        ("playback".into(), s(playback_name(m.playback))),
        ("length_us".into(), m.length_us.into()),
        ("position_us".into(), m.position_us.into()),
        ("rate".into(), m.rate.into()),
        ("can_next".into(), m.can_next.into()),
        ("can_previous".into(), m.can_previous.into()),
    ])
}

fn timer_dict(snap: &Snapshot) -> Dict {
    let Some(t) = &snap.timer else { return Dict::new() };
    Dict::from([
        ("total_ms".into(), t.total_ms.into()),
        ("remaining_ms".into(), t.remaining_ms.into()),
        ("running".into(), t.running.into()),
    ])
}

fn notifications_dict(snap: &Snapshot) -> Dict {
    let popup: Dict = match &snap.popup {
        None => Dict::new(),
        Some(p) => Dict::from([
            ("app".into(), s(&p.app)),
            ("icon".into(), s(&p.icon)),
            (
                "urgency".into(),
                s(match p.urgency {
                    Urgency::Low => "low",
                    Urgency::Normal => "normal",
                    Urgency::Critical => "critical",
                }),
            ),
        ]),
    };
    Dict::from([("unread".into(), snap.unread.into()), ("dnd".into(), snap.dnd.into()), ("popup".into(), popup.into())])
}

fn device_dict(snap: &Snapshot) -> Dict {
    let Some(d) = &snap.device else { return Dict::new() };
    let kind = match d.kind {
        DeviceKind::Headphones => "headphones",
        DeviceKind::Speaker => "speaker",
        DeviceKind::Other => "other",
    };
    Dict::from([
        ("name".into(), s(&d.name)),
        ("kind".into(), s(kind)),
        ("battery".into(), d.battery.map_or(-1, i32::from).into()),
    ])
}

fn osd_text_map(snap: &Snapshot) -> HashMap<String, String> {
    HashMap::from([("icon".into(), snap.osd_text.0.clone()), ("text".into(), snap.osd_text.1.clone())])
}

fn style_map(snap: &Snapshot) -> HashMap<String, String> {
    snap.style.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

fn page_of(snap: &Snapshot) -> &'static str {
    match snap.view {
        View::Open(p) => page_name(p),
        _ => "",
    }
}

/// Tüm durum, özellik adlarıyla. Kilitliyken `for_lock` uygulanmış olmalı.
fn props(snap: &Snapshot, locked: bool) -> Vec<(&'static str, OwnedValue)> {
    vec![
        ("View", s(view_name(snap.view))),
        ("Page", s(page_of(snap))),
        ("Visible", snap.visible.into()),
        ("Locked", locked.into()),
        ("Music", music_dict(snap.music.as_ref()).into()),
        ("Volume", snap.volume.into()),
        ("Microphone", snap.microphone.into()),
        ("Brightness", snap.brightness.into()),
        ("KeyboardBrightness", snap.keyboard_brightness.into()),
        ("Layout", s(&snap.layout)),
        ("OsdText", osd_text_map(snap).into()),
        ("Timer", timer_dict(snap).into()),
        ("Notifications", notifications_dict(snap).into()),
        ("Device", device_dict(snap).into()),
        ("Style", style_map(snap).into()),
    ]
}

/// Şimdiki durum, kilitliyse kilit ekranına göre.
fn current() -> Snapshot {
    let snap = state::current();
    if locked() { snap.for_lock() } else { snap }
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

    // ---------- durum (docs/STATE.md) ----------

    /// Tüm durum tek sözlükte; anahtarlar özellik adlarıdır.
    fn snapshot(&self) -> Dict {
        props(&current(), locked()).into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }
    #[zbus(signal)]
    async fn state_changed(emitter: &SignalEmitter<'_>, state: Dict) -> zbus::Result<()>;

    fn play_pause(&self) {
        (self.sink)(Msg::Control(Control::PlayPause));
    }
    fn next(&self) {
        (self.sink)(Msg::Control(Control::Next));
    }
    fn previous(&self) {
        (self.sink)(Msg::Control(Control::Previous));
    }
    fn timer_toggle(&self) {
        (self.sink)(Msg::Control(Control::TimerToggle));
    }
    fn dismiss_popup(&self) {
        (self.sink)(Msg::Control(Control::DismissPopup));
    }

    #[zbus(property)]
    fn view(&self) -> String {
        view_name(current().view).into()
    }
    #[zbus(property)]
    fn page(&self) -> String {
        page_of(&current()).into()
    }
    #[zbus(property)]
    fn visible(&self) -> bool {
        current().visible
    }
    #[zbus(property)]
    fn locked(&self) -> bool {
        locked()
    }
    #[zbus(property)]
    fn music(&self) -> Dict {
        music_dict(current().music.as_ref())
    }
    #[zbus(property)]
    fn volume(&self) -> u8 {
        current().volume
    }
    #[zbus(property)]
    fn microphone(&self) -> u8 {
        current().microphone
    }
    #[zbus(property)]
    fn brightness(&self) -> u8 {
        current().brightness
    }
    #[zbus(property)]
    fn keyboard_brightness(&self) -> u8 {
        current().keyboard_brightness
    }
    #[zbus(property)]
    fn layout(&self) -> String {
        current().layout
    }
    #[zbus(property)]
    fn osd_text(&self) -> HashMap<String, String> {
        osd_text_map(&current())
    }
    #[zbus(property)]
    fn timer(&self) -> Dict {
        timer_dict(&current())
    }
    #[zbus(property)]
    fn notifications(&self) -> Dict {
        notifications_dict(&current())
    }
    #[zbus(property)]
    fn device(&self) -> Dict {
        device_dict(&current())
    }
    #[zbus(property)]
    fn style(&self) -> HashMap<String, String> {
        style_map(&current())
    }
}

/// Durum değişince `PropertiesChanged` (yalnız değişen özellikler) ve `StateChanged` (tüm durum) yayar.
async fn forward(conn: zbus::Connection) {
    let emitter = match SignalEmitter::new(&conn, PATH) {
        Ok(e) => e,
        Err(e) => return log("dbus", format!("durum yayıcısı kurulamadı: {e}")),
    };
    let changes = state::changes();
    let mut sent: HashMap<&'static str, OwnedValue> = HashMap::new();
    while changes.recv().await.is_ok() {
        let Some((snap, at)) = state::latest() else { continue };
        let locked = locked();
        let snap = if locked { snap.for_lock() } else { snap };
        // Karşılaştırma alındığı anki durumla: yalnız zaman ilerlediyse özellik değişmiş sayılmaz.
        let now: HashMap<&'static str, OwnedValue> = props(&snap, locked).into_iter().collect();
        let changed: HashMap<&str, Value<'_>> =
            now.iter().filter(|(k, v)| sent.get(*k) != Some(*v)).map(|(k, v)| (*k, Value::from(v.clone()))).collect();
        if changed.is_empty() {
            continue;
        }
        let iface = InterfaceName::from_static_str_unchecked(IFACE);
        if let Err(e) = zbus::fdo::Properties::properties_changed(&emitter, iface, changed, Cow::Borrowed(&[])).await {
            log("dbus", format!("PropertiesChanged yayılamadı: {e}"));
        }
        let full: Dict = props(&snap.advanced(at.elapsed()), locked).into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        if let Err(e) = Service::state_changed(&emitter, full).await {
            log("dbus", format!("StateChanged yayılamadı: {e}"));
        }
        sent = now;
    }
}

fn set_locked(on: bool) {
    if LOCKED.swap(on, Ordering::Relaxed) != on {
        state::wake();
    }
}

/// Ekran kilidini izler. `ActiveChanged(true)` kilit tamamlanınca gelir; kilit ekranı ondan önce açılır. Bu
/// yüzden `org.kde.screensaver.AboutToLock` da kilit sayılır. Kilit gerçekleşmezse (iptal) birkaç saniye
/// sonra `GetActive` ile düzeltilir.
async fn watch_lock(conn: zbus::Connection) -> zbus::Result<()> {
    const DEST: &str = "org.freedesktop.ScreenSaver";
    let saver = zbus::Proxy::new(&conn, DEST, "/ScreenSaver", "org.freedesktop.ScreenSaver").await?;
    let kde = zbus::Proxy::new(&conn, DEST, "/ScreenSaver", "org.kde.screensaver").await?;
    let mut active = saver.receive_signal("ActiveChanged").await?;
    let mut about = kde.receive_signal("AboutToLock").await?;
    crate::wait_for_name(&conn, DEST).await?;
    if let Ok(on) = saver.call::<_, _, bool>("GetActive", &()).await {
        set_locked(on);
    }
    enum Got {
        Active(Option<bool>),
        AboutToLock,
        Recheck,
        Ended,
    }
    // AboutToLock'tan sonra kilit gerçekleşmezse (iptal) ActiveChanged gelmez: bu andan sonra asıl durum sorulur.
    let mut recheck: Option<std::time::Instant> = None;
    loop {
        let timer = async {
            match recheck {
                Some(at) => {
                    async_io::Timer::at(at).await;
                    Got::Recheck
                }
                None => std::future::pending().await,
            }
        };
        let signals = futures_lite::future::or(
            async {
                match active.next().await {
                    Some(msg) => Got::Active(msg.body().deserialize::<bool>().ok()),
                    None => Got::Ended,
                }
            },
            async {
                match about.next().await {
                    Some(_) => Got::AboutToLock,
                    None => Got::Ended,
                }
            },
        );
        match futures_lite::future::or(signals, timer).await {
            Got::Active(Some(on)) => {
                recheck = None;
                set_locked(on);
            }
            Got::Active(None) => {}
            Got::AboutToLock => {
                set_locked(true);
                recheck = Some(std::time::Instant::now() + Duration::from_secs(10));
            }
            Got::Recheck => {
                recheck = None;
                if let Ok(on) = saver.call::<_, _, bool>("GetActive", &()).await {
                    set_locked(on);
                }
            }
            Got::Ended => return Ok(()),
        }
    }
}

pub async fn serve(conn: zbus::Connection, sink: Sink) {
    let placement = Mutex::new(Config::load().placement);
    if let Err(e) = conn.object_server().at(PATH, Service { sink, placement }).await {
        log("dbus", format!("{PATH} yayımlanamadı: {e}"));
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
    let lock = {
        let conn = conn.clone();
        async move {
            if let Err(e) = watch_lock(conn).await {
                log("kilit", format!("ekran kilidi izlenemiyor: {e}"));
            }
        }
    };
    futures_lite::future::zip(forward(conn), lock).await;
}
