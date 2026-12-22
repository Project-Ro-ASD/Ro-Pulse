// SPDX-License-Identifier: GPL-3.0-or-later
//! Adanın durum makinesi.
//!
//! Gösterilecek görünüm şu sırayla seçilir (ilk eşleşen kazanır):
//! 1. anlık olay (ses, bildirim, pano…), 2. açık ada (seçili sayfa), 3. müzik, 4. zamanlayıcı, 5. boşta.
//!
//! Anlık olay kuralları:
//! - Yeni olay eskisinin yerini alır, kuyruk yok; aynı tür art arda gelirse süre baştan başlar.
//! - Anlık olay gelince açık ada kapanır.
//! - Bildirim gösterilirken gelen pano ve cihaz olayı onu kesmez; ses ve parlaklık her zaman keser.
//! - Ses + müzik ve bildirim kartında imleç adanın üstündeyse süre durur, ayrılınca 0,9 sn sonra kapanır.
//! - Olay süresi ayarı tüm süreleri çarpar.

use crate::tr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::config::{Config, Fullscreen, Idle, MusicView};
use crate::event::{Device, Event, Music, Notification, Playback, Screen, Urgency, Weather};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Music,
    Notifications,
    Weather,
    Clipboard,
    Timer,
}

impl Page {
    pub const ALL: [Page; 5] = [Page::Music, Page::Notifications, Page::Weather, Page::Clipboard, Page::Timer];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Idle,
    /// Müzik ilk başladığında: kapak, parça · sanatçı.
    Intro,
    Music,
    Timer,
    Volume,
    /// Ses değişti ve müzik var: parça denetimleri + ses çubuğu.
    VolumeMusic,
    Microphone,
    Brightness,
    KeyboardBrightness,
    KeyboardLayout,
    /// Plasma'nın genel metin göstergesi.
    OsdText,
    Clipboard,
    Device,
    /// Bildirim kartı.
    Notification,
    Open(Page),
}

impl View {
    /// Bu görünüm anlık mı (süresi dolunca kalıcı duruma döner).
    pub fn is_transient(self) -> bool {
        !matches!(self, View::Idle | View::Music | View::Timer | View::Open(_))
    }

    /// Temel süre (ms), olay süresi çarpanından önce.
    fn base_ms(self) -> u64 {
        match self {
            View::Intro => 2600,
            View::VolumeMusic => 2400,
            View::Clipboard => 1800,
            View::Device | View::Timer => 2500,
            View::Notification => 5000,
            View::Volume | View::Microphone | View::Brightness | View::KeyboardBrightness | View::KeyboardLayout => 1600,
            View::OsdText => 2000,
            _ => 0,
        }
    }
}

/// Geri sayım.
#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    pub total: Duration,
    /// Duraklatıldığında ya da başlatıldığında kalan süre.
    left: Duration,
    /// Çalışıyorsa başlama anı.
    since: Option<Instant>,
}

impl Timer {
    pub fn new(total: Duration, now: Instant) -> Self {
        Timer { total, left: total, since: Some(now) }
    }
    pub fn remaining(&self, now: Instant) -> Duration {
        match self.since {
            Some(s) => self.left.saturating_sub(now.saturating_duration_since(s)),
            None => self.left,
        }
    }
    pub fn running(&self) -> bool {
        self.since.is_some()
    }
    pub fn toggle(&mut self, now: Instant) {
        match self.since {
            Some(_) => {
                self.left = self.remaining(now);
                self.since = None;
            }
            None => self.since = Some(now),
        }
    }
    /// 0..=1, kalan oran.
    pub fn fraction(&self, now: Instant) -> f32 {
        if self.total.is_zero() {
            0.0
        } else {
            self.remaining(now).as_secs_f32() / self.total.as_secs_f32()
        }
    }
}

#[derive(Clone, Debug)]
struct Transient {
    view: View,
    /// `None`: imleç üstünde, süre durdu.
    until: Option<Instant>,
}

/// Pano öğesi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipItem {
    pub text: String,
    pub pinned: bool,
}

/// Pulse'un kendi bildirimleri (zamanlayıcı) bu sayıdan geriye doğru numaralanır.
const OWN_ID_BASE: u32 = u32::MAX - 1_000_000;
const HISTORY_MAX: usize = 50;
const CLIP_MAX: usize = 20;

#[derive(Clone, Debug)]
pub struct Pulse {
    pub config: Config,

    pub music: Option<Music>,
    /// `music.position_us`'ın okunduğu an.
    music_at: Option<Instant>,

    pub volume: u8,
    pub microphone: u8,
    pub brightness: u8,
    pub keyboard_brightness: u8,
    pub layout: String,
    pub osd_text: (String, String),

    /// En yeni önce.
    pub notifications: Vec<Notification>,
    pub unread: usize,
    pub dnd: bool,
    /// Kartı gösterilen bildirim.
    pub popup: Option<u32>,
    own_ids: u32,

    pub clipboard: Vec<ClipItem>,
    clipboard_seen: bool,

    pub device: Option<Device>,
    pub screen: Screen,
    /// Etkin pencerenin uygulama kimliği.
    pub active_app: String,
    pub weather: Option<Weather>,
    pub weather_error: Option<String>,
    pub timer: Option<Timer>,

    open: bool,
    pub page: Page,
    transient: Option<Transient>,
}

impl Pulse {
    pub fn new(config: Config) -> Self {
        Pulse {
            config,
            music: None,
            music_at: None,
            volume: 0,
            microphone: 0,
            brightness: 0,
            keyboard_brightness: 0,
            layout: String::new(),
            osd_text: (String::new(), String::new()),
            notifications: Vec::new(),
            unread: 0,
            dnd: false,
            popup: None,
            own_ids: 0,
            clipboard: Vec::new(),
            clipboard_seen: false,
            device: None,
            screen: Screen::Normal,
            active_app: String::new(),
            weather: None,
            weather_error: None,
            timer: None,
            open: false,
            page: Page::Music,
            transient: None,
        }
    }

    // ---------- okuma ----------

    pub fn view(&self) -> View {
        if let Some(t) = &self.transient {
            return t.view;
        }
        if self.open {
            return View::Open(self.page);
        }
        if self.music_active() && self.config.music_view == MusicView::Always {
            return View::Music;
        }
        if self.timer.is_some() && self.config.modules.timer {
            return View::Timer;
        }
        View::Idle
    }

    pub fn is_open(&self) -> bool {
        self.open && self.transient.is_none()
    }

    pub fn music_active(&self) -> bool {
        self.config.modules.music && self.music.as_ref().is_some_and(|m| m.playback != Playback::Stopped)
    }

    pub fn playing(&self) -> bool {
        self.config.modules.music && self.music.as_ref().is_some_and(|m| m.playback == Playback::Playing)
    }

    /// Şimdiki çalma konumu (mikrosaniye).
    pub fn music_position(&self, now: Instant) -> i64 {
        let Some(m) = &self.music else { return 0 };
        let mut p = m.position_us;
        if m.playback == Playback::Playing {
            if let Some(at) = self.music_at {
                p += (now.saturating_duration_since(at).as_secs_f64() * 1e6 * m.rate) as i64;
            }
        }
        if m.length_us > 0 { p.clamp(0, m.length_us) } else { p.max(0) }
    }

    pub fn popup_notification(&self) -> Option<&Notification> {
        let id = self.popup?;
        self.notifications.iter().find(|n| n.id == id)
    }

    /// Açık modüllerin sayfaları.
    pub fn pages(&self) -> Vec<Page> {
        let m = self.config.modules;
        Page::ALL
            .into_iter()
            .filter(|p| match p {
                Page::Music => m.music,
                Page::Notifications => m.notifications,
                Page::Weather => m.weather,
                Page::Clipboard => m.clipboard,
                Page::Timer => m.timer,
            })
            .collect()
    }

    /// Ada görünür mü. Görünmüyorsa yüzey eşlenmez, hiç çizim yapılmaz.
    pub fn visible(&self) -> bool {
        let view = self.view();
        if self.quiet_fullscreen() {
            // Film, oyun ve diğer tam ekranlar: kendiliğinden hiç gelmez; yalnız izinli olaylarda iner.
            return match self.config.fullscreen {
                Fullscreen::Never => false,
                Fullscreen::Show => true,
                Fullscreen::Peek => self.open || allowed_in_quiet(view),
            };
        }
        match self.screen {
            Screen::Game => return false,
            Screen::Fullscreen => match self.config.fullscreen {
                Fullscreen::Never => return false,
                Fullscreen::Peek if !view.is_transient() && !self.open => return false,
                _ => {}
            },
            Screen::Maximized if view == View::Idle && !self.open => return false,
            Screen::Maximized | Screen::Normal => {}
        }
        !(view == View::Idle && self.config.idle == Idle::Hide && self.unread == 0 && !self.dnd)
    }

    /// Bir sonraki uyanma anı: anlık olayın bitişi, zamanlayıcının bitişi ya da (görünürken) saniyelik
    /// sayaç. `None`: uyanmaya gerek yok.
    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = self.transient.as_ref().and_then(|t| t.until);
        if let Some(t) = &self.timer {
            if t.running() {
                let left = t.remaining(now);
                let end = now + left;
                next = Some(next.map_or(end, |n| n.min(end)));
                // Rakamlar ekrandaysa: açık sayfada saniyede bir; kompakt ve baloncukta dakikada bir,
                // son dakikada saniyede bir. Her görsel değişiklik CPU tuttuğundan gereksiz kare yok.
                let page = self.view() == View::Open(Page::Timer);
                let compact = self.view() == View::Timer || self.bubble();
                if (page || compact) && self.visible() {
                    let sub = left.subsec_nanos();
                    let to_second = Duration::from_nanos(if sub == 0 { 1_000_000_000 } else { u64::from(sub) });
                    let step = if page || left <= Duration::from_secs(60) {
                        to_second
                    } else {
                        // Bir sonraki tam dakikaya (kalan süre 60'ın katına indiğinde).
                        let secs = left.as_secs() % 60;
                        to_second + Duration::from_secs(if secs == 0 { 59 } else { secs - 1 }.min(59))
                    };
                    let tick = now + step;
                    next = Some(next.map_or(tick, |n| n.min(tick)));
                }
            }
        }
        next
    }

    /// Tam ekranda ada gizliyken üst kenardaki ince yakalama bölgesi gerekir mi (bekletince açılır).
    pub fn hot_zone(&self) -> bool {
        let allowed = match self.screen {
            Screen::Fullscreen => !self.quiet_fullscreen() && self.config.fullscreen != Fullscreen::Never,
            Screen::Maximized => true,
            Screen::Normal | Screen::Game => false,
        };
        allowed && !self.visible()
    }

    /// Tutamaçsız tam ekran: oyun ya da tarayıcı olmayan her tam ekran (film, oynatıcı…) ya da medya
    /// çalan tarayıcı. Kendiliğinden hiçbir şey gelmez.
    pub fn quiet_fullscreen(&self) -> bool {
        match self.screen {
            Screen::Game => true,
            Screen::Fullscreen => match browser_key(&self.active_app) {
                None => true,
                Some(key) => self.playing() && self.music.as_ref().is_some_and(|m| {
                    m.player.to_ascii_lowercase().contains(key) || m.desktop_entry.to_ascii_lowercase().contains(key)
                }),
            },
            Screen::Normal | Screen::Maximized => false,
        }
    }

    /// Müzik ve zamanlayıcı birlikteyse zamanlayıcı yan baloncukta durur.
    pub fn bubble(&self) -> bool {
        self.timer.is_some() && self.config.modules.timer && self.view() == View::Music
    }

    // ---------- olaylar ----------

    /// Olayı uygular. Ekranda bir şey değiştiyse `true`.
    pub fn apply(&mut self, event: Event, now: Instant) -> bool {
        let m = self.config.modules;
        match event {
            Event::MusicChanged(music) => {
                if !m.music {
                    return false;
                }
                let was_active = self.music_active();
                let starts = music.playback == Playback::Playing && !was_active;
                let track_changed = music.playback == Playback::Playing
                    && self.music.as_ref().is_some_and(|old| old.title != music.title || old.artist != music.artist);
                self.music = if music.playback == Playback::Stopped { None } else { Some(music) };
                self.music_at = Some(now);
                if (starts || track_changed) && !self.open {
                    self.flash(View::Intro, now);
                }
                if !self.music_active() {
                    self.drop_view(View::Intro);
                }
                true
            }
            Event::MusicGone => {
                self.music = None;
                self.music_at = None;
                self.drop_view(View::Intro);
                self.drop_view(View::VolumeMusic);
                true
            }
            Event::MusicSeeked(pos) => {
                if let Some(mu) = &mut self.music {
                    mu.position_us = pos;
                    self.music_at = Some(now);
                }
                self.open && self.page == Page::Music
            }
            Event::Volume(v) if m.osd => {
                self.volume = v.min(100);
                let view = if self.music_active() && self.config.volume_music_controls { View::VolumeMusic } else { View::Volume };
                self.flash(view, now);
                true
            }
            Event::Microphone(v) if m.osd => {
                self.microphone = v.min(100);
                self.flash(View::Microphone, now);
                true
            }
            Event::Brightness(v) if m.osd => {
                self.brightness = v.min(100);
                self.flash(View::Brightness, now);
                true
            }
            Event::KeyboardBrightness(v) if m.osd => {
                self.keyboard_brightness = v.min(100);
                self.flash(View::KeyboardBrightness, now);
                true
            }
            Event::KeyboardLayout(name) if m.osd => {
                self.layout = name;
                self.flash(View::KeyboardLayout, now);
                true
            }
            Event::OsdText(icon, text) if m.osd => {
                self.osd_text = (icon, text);
                self.flash(View::OsdText, now);
                true
            }
            Event::Notified(n) if m.notifications => {
                self.notify(n, now);
                true
            }
            Event::NotificationClosed(id) => {
                let before = self.notifications.len();
                self.notifications.retain(|n| n.id != id);
                if self.popup == Some(id) {
                    self.popup = None;
                    self.drop_view(View::Notification);
                }
                self.unread = self.unread.min(self.notifications.len());
                before != self.notifications.len()
            }
            Event::DoNotDisturb(on) => {
                let changed = self.dnd != on;
                self.dnd = on;
                changed
            }
            Event::ClipboardHistory(items) if m.clipboard => {
                let newest_changed = self.clipboard.iter().find(|c| !c.pinned).map(|c| &c.text) != items.first();
                let pinned: Vec<ClipItem> = self.clipboard.iter().filter(|c| c.pinned).cloned().collect();
                let mut list = pinned.clone();
                list.extend(
                    items.into_iter().filter(|t| !pinned.iter().any(|p| &p.text == t)).map(|text| ClipItem { text, pinned: false }),
                );
                list.truncate(CLIP_MAX);
                self.clipboard = list;
                if self.clipboard_seen && newest_changed && !self.clipboard.iter().all(|c| c.pinned) {
                    self.flash(View::Clipboard, now);
                }
                self.clipboard_seen = true;
                true
            }
            Event::DeviceConnected(d) if m.bluetooth => {
                self.device = Some(d);
                self.flash(View::Device, now);
                true
            }
            Event::DeviceBattery(name, pct) => match &mut self.device {
                Some(d) if d.name == name => {
                    d.battery = Some(pct);
                    self.view() == View::Device
                }
                _ => false,
            },
            Event::Screen(sc) => {
                let changed = self.screen != sc;
                self.screen = sc;
                if sc == Screen::Game {
                    // Oyun başladı: açık ada ve anlık olay kapanır.
                    self.open = false;
                    self.transient = None;
                    self.popup = None;
                }
                changed
            }
            Event::ActiveApp(app) => {
                let changed = self.active_app != app;
                self.active_app = app;
                changed && self.screen == Screen::Fullscreen
            }
            Event::Covered(c) => self.apply(Event::Screen(if c { Screen::Fullscreen } else { Screen::Normal }), now),
            Event::WeatherLoaded(w) => {
                self.weather = Some(w);
                self.weather_error = None;
                true
            }
            Event::WeatherReset => {
                self.weather = None;
                self.weather_error = None;
                true
            }
            Event::WeatherFailed(e) => {
                self.weather_error = Some(e);
                true
            }
            // Kapalı modüllerin olayları.
            _ => false,
        }
    }

    fn notify(&mut self, n: Notification, now: Instant) {
        let id = n.id;
        let critical = n.urgency == Urgency::Critical;
        if let Some(old) = self.notifications.iter_mut().find(|o| o.id == id) {
            *old = n;
        } else {
            self.notifications.insert(0, n);
            self.notifications.truncate(HISTORY_MAX);
            self.unread += 1;
        }
        if self.dnd && !critical {
            return;
        }
        self.popup = Some(id);
        self.flash(View::Notification, now);
    }

    /// Anlık olayı gösterir. Bildirim gösterilirken pano ve cihaz olayları onu kesmez.
    fn flash(&mut self, view: View, now: Instant) {
        // Tutamaçsız tam ekranda yalnız ses/parlaklık gibi göstergeler ve müzik iner (bildirim, pano, cihaz
        // ve zamanlayıcı inmez; bildirim geçmişe yine yazılır).
        if self.quiet_fullscreen() && self.config.fullscreen == Fullscreen::Peek && !allowed_in_quiet(view) {
            return;
        }
        if let Some(t) = &self.transient {
            if t.view == View::Notification && matches!(view, View::Clipboard | View::Device) {
                return;
            }
        }
        let mut ms = view.base_ms() as f32 * self.config.duration.factor();
        if view == View::Notification && self.popup_notification().is_some_and(|n| n.urgency == Urgency::Critical) {
            ms *= 2.0;
        }
        self.open = false;
        self.transient = Some(Transient { view, until: Some(now + Duration::from_millis(ms as u64)) });
    }

    fn drop_view(&mut self, view: View) {
        if self.transient.as_ref().is_some_and(|t| t.view == view) {
            self.transient = None;
        }
    }

    /// Süreleri işler: biten anlık olay, biten zamanlayıcı. Ekranda bir şey değiştiyse `true`.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        if let Some(t) = &self.transient {
            if t.until.is_some_and(|u| u <= now) {
                if t.view == View::Notification {
                    self.popup = None;
                }
                self.transient = None;
                changed = true;
            }
        }
        if let Some(t) = &self.timer {
            if t.running() && t.remaining(now).is_zero() {
                let total = t.total;
                self.timer = None;
                self.own_ids += 1;
                let n = Notification {
                    id: OWN_ID_BASE - self.own_ids,
                    app: "Ro Pulse".into(),
                    icon: "chronometer".into(),
                    summary: tr("Time is up").into(),
                    body: tr("The {} timer has finished.").replacen("{}", &format_minutes(total), 1),
                    actions: vec![],
                    urgency: Urgency::Normal,
                    time: unix_now(),
                };
                if self.config.modules.notifications {
                    self.notify(n, now);
                }
                changed = true;
            } else if t.running() {
                changed |= matches!(self.view(), View::Timer | View::Open(Page::Timer)) || self.bubble();
            }
        }
        changed
    }

    // ---------- kullanıcı eylemleri ----------

    /// Adayı açar. `page` yoksa: okunmamış bildirim → bildirimler, müzik → müzik, zamanlayıcı → zamanlayıcı,
    /// yoksa bildirimler ya da hava. Hiç sayfa açık değilse ya da ekranı kaplayan pencerede "hiç gösterme"
    /// seçiliyse açılmaz.
    pub fn open(&mut self, page: Option<Page>) -> bool {
        let pages = self.pages();
        let blocked = match self.screen {
            Screen::Game | Screen::Fullscreen => self.config.fullscreen == Fullscreen::Never,
            Screen::Normal | Screen::Maximized => false,
        };
        if pages.is_empty() || blocked {
            return false;
        }
        if let Some(t) = &self.transient {
            if t.view == View::Notification {
                self.popup = None;
            }
        }
        self.transient = None;
        let wanted = page.unwrap_or(if self.open {
            self.page
        } else if self.unread > 0 && pages.contains(&Page::Notifications) {
            Page::Notifications
        } else if self.music_active() {
            Page::Music
        } else if self.timer.is_some() && pages.contains(&Page::Timer) {
            Page::Timer
        } else if pages.contains(&Page::Notifications) {
            Page::Notifications
        } else {
            Page::Weather
        });
        self.page = if pages.contains(&wanted) { wanted } else { pages[0] };
        if self.page == Page::Notifications {
            self.unread = 0;
        }
        self.open = true;
        true
    }

    pub fn close(&mut self) -> bool {
        std::mem::replace(&mut self.open, false)
    }

    /// İmleç adanın üstüne geldi (`true`) ya da ayrıldı. Ses + müzik ve bildirim kartında süreyi durdurur.
    pub fn hold(&mut self, over: bool, now: Instant) {
        if let Some(t) = &mut self.transient {
            if matches!(t.view, View::VolumeMusic | View::Notification) {
                t.until = if over { None } else { Some(now + Duration::from_millis(900)) };
            }
        }
    }

    /// Ses + müzik görünümünde düğmeye basınca süre baştan başlar.
    pub fn touch(&mut self, now: Instant) {
        if let Some(t) = &mut self.transient {
            if t.view == View::VolumeMusic && t.until.is_some() {
                t.until = Some(now + Duration::from_millis(2400));
            }
        }
    }

    /// Bildirim kartını kapatır; bildirim geçmişte kalır.
    pub fn dismiss_popup(&mut self) {
        self.popup = None;
        self.drop_view(View::Notification);
    }

    pub fn remove_notification(&mut self, id: u32) {
        self.notifications.retain(|n| n.id != id);
        if self.popup == Some(id) {
            self.dismiss_popup();
        }
        self.unread = self.unread.min(self.notifications.len());
    }

    pub fn clear_notifications(&mut self) {
        self.notifications.clear();
        self.unread = 0;
        self.dismiss_popup();
    }

    pub fn toggle_pin(&mut self, text: &str) {
        if let Some(c) = self.clipboard.iter_mut().find(|c| c.text == text) {
            c.pinned = !c.pinned;
        }
        self.clipboard.sort_by_key(|c| !c.pinned);
    }

    pub fn clear_clipboard(&mut self) {
        self.clipboard.retain(|c| c.pinned);
    }

    pub fn timer_start(&mut self, total: Duration, now: Instant) {
        if !self.config.modules.timer {
            return;
        }
        self.timer = Some(Timer::new(total, now));
        if self.screen == Screen::Fullscreen && self.config.fullscreen == Fullscreen::Peek {
            self.flash(View::Timer, now);
        }
    }

    pub fn timer_toggle(&mut self, now: Instant) {
        if let Some(t) = &mut self.timer {
            t.toggle(now);
        }
    }

    pub fn timer_cancel(&mut self) {
        self.timer = None;
    }

    pub fn set_config(&mut self, config: Config) {
        self.config = config;
        if !self.config.modules.music {
            self.music = None;
        }
        if !self.config.modules.timer {
            self.timer = None;
        }
        if self.open && !self.pages().contains(&self.page) {
            self.open = false;
        }
    }
}

/// Tutamaçsız tam ekranda inebilen anlık görünümler.
fn allowed_in_quiet(v: View) -> bool {
    matches!(
        v,
        View::Volume | View::VolumeMusic | View::Brightness | View::KeyboardBrightness | View::Microphone | View::KeyboardLayout | View::OsdText | View::Intro
    )
}

/// Uygulama kimliği bir tarayıcıysa, MPRIS oynatıcı adında aranacak anahtar.
fn browser_key(app_id: &str) -> Option<&'static str> {
    const BROWSERS: &[&str] = &[
        "firefox", "librewolf", "waterfox", "floorp", "zen", "chromium", "chrome", "brave", "vivaldi", "opera", "edge",
        "epiphany", "falkon", "konqueror", "qutebrowser",
    ];
    let id = app_id.to_ascii_lowercase();
    BROWSERS.iter().copied().find(|b| id.contains(b))
}

pub fn format_minutes(d: Duration) -> String {
    let s = d.as_secs();
    if s % 60 == 0 { format!("{} {}", s / 60, tr("minute")) } else { format!("{}:{:02}", s / 60, s % 60) }
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Duration as Dur, Idle};
    use crate::event::{DeviceKind, Playback};

    fn music(p: Playback) -> Music {
        Music {
            player: "org.mpris.MediaPlayer2.test".into(),
            identity: "Test".into(),
            desktop_entry: "test".into(),
            playback: p,
            title: "Gece Vapuru".into(),
            artist: "Kıyı Orkestrası".into(),
            art: None,
            length_us: 214_000_000,
            position_us: 0,
            rate: 1.0,
            can_next: true,
            can_previous: true,
            can_seek: true,
        }
    }

    fn note(id: u32, urgency: Urgency) -> Notification {
        Notification {
            id,
            app: "Ro Store".into(),
            icon: "".into(),
            summary: "Güncellemeler hazır".into(),
            body: "12 paket".into(),
            actions: vec![],
            urgency,
            time: 0,
        }
    }

    fn ms(t: Instant, n: u64) -> Instant {
        t + Duration::from_millis(n)
    }

    /// Parçayı hep gösteren ayar.
    fn hep_goster() -> Config {
        Config { music_view: MusicView::Always, ..Config::default() }
    }

    #[test]
    fn muzik_ontanimli_kisa_gorunur_ve_kuculur() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        assert_eq!(p.view(), View::Intro);
        p.tick(ms(t, 2700));
        assert_eq!(p.view(), View::Idle, "çalarken de küçülür");
        p.apply(Event::MusicChanged(music(Playback::Paused)), ms(t, 3000));
        assert_eq!(p.view(), View::Idle, "duraklatınca büyümez");
        let mut next = music(Playback::Playing);
        next.title = "Poyraz".into();
        p.apply(Event::MusicChanged(next), ms(t, 4000));
        assert_eq!(p.view(), View::Intro, "yeni parçada yine görünür");
        p.tick(ms(t, 7000));
        assert!(p.open(None));
        assert_eq!(p.view(), View::Open(Page::Music), "açınca müzik sayfası gelir");
        p.close();
        assert_eq!(p.view(), View::Idle);
        p.apply(Event::Volume(20), ms(t, 8000));
        assert_eq!(p.view(), View::VolumeMusic, "ses göstergesinde parça denetimleri kalır");
    }

    #[test]
    fn muzik_baslayinca_giris_sonra_kompakt() {
        let t = Instant::now();
        let mut p = Pulse::new(hep_goster());
        assert_eq!(p.view(), View::Idle);
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        assert_eq!(p.view(), View::Intro);
        assert!(p.tick(ms(t, 2700)));
        assert_eq!(p.view(), View::Music);
        p.apply(Event::MusicChanged(music(Playback::Paused)), ms(t, 3000));
        assert_eq!(p.view(), View::Music, "duraklatılmış müzik etkin sayılır");
        p.apply(Event::MusicChanged(music(Playback::Stopped)), ms(t, 3100));
        assert_eq!(p.view(), View::Idle);
    }

    #[test]
    fn ses_muzik_varken_denetimlerle_gelir_ve_suresi_carpilir() {
        let t = Instant::now();
        let mut c = Config::default();
        c.duration = Dur::Long;
        let mut p = Pulse::new(c);
        p.apply(Event::Volume(40), t);
        assert_eq!(p.view(), View::Volume);
        assert!(!p.tick(ms(t, 1600 * 16 / 10 - 10)));
        assert!(p.tick(ms(t, 1600 * 16 / 10 + 10)));
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        p.apply(Event::Volume(50), t);
        assert_eq!(p.view(), View::VolumeMusic);
    }

    #[test]
    fn bildirim_pano_tarafindan_kesilmez_ses_tarafindan_kesilir() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::ClipboardHistory(vec!["a".into()]), t);
        assert_eq!(p.view(), View::Idle, "ilk pano okuması gösterge çıkarmaz");
        p.apply(Event::Notified(note(7, Urgency::Normal)), t);
        assert_eq!(p.view(), View::Notification);
        p.apply(Event::ClipboardHistory(vec!["b".into(), "a".into()]), t);
        assert_eq!(p.view(), View::Notification);
        p.apply(Event::Volume(10), t);
        assert_eq!(p.view(), View::Volume);
        assert_eq!(p.unread, 1);
    }

    #[test]
    fn rahatsiz_etme_karti_gostermez_onemliyi_gosterir() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::DoNotDisturb(true), t);
        p.apply(Event::Notified(note(1, Urgency::Normal)), t);
        assert_eq!(p.view(), View::Idle);
        assert_eq!(p.unread, 1);
        p.apply(Event::Notified(note(2, Urgency::Critical)), t);
        assert_eq!(p.view(), View::Notification);
        assert!(!p.tick(ms(t, 9000)), "önemli bildirim iki kat kalır");
    }

    #[test]
    fn imlec_ustundeyken_kart_kalir() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::Notified(note(1, Urgency::Normal)), t);
        p.hold(true, ms(t, 100));
        assert!(!p.tick(ms(t, 60_000)));
        p.hold(false, ms(t, 60_000));
        assert!(p.tick(ms(t, 61_000)));
        assert_eq!(p.view(), View::Idle);
        assert_eq!(p.notifications.len(), 1, "geçmişte kalır");
    }

    #[test]
    fn acilinca_okunmamis_bildirim_once_gelir() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        p.apply(Event::Notified(note(1, Urgency::Normal)), t);
        assert!(p.open(None));
        assert_eq!(p.view(), View::Open(Page::Notifications));
        assert_eq!(p.unread, 0);
        p.close();
        assert!(p.open(None));
        assert_eq!(p.view(), View::Open(Page::Music));
    }

    #[test]
    fn gorunurluk_kurallari() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        assert!(p.visible());
        p.apply(Event::Covered(true), t);
        assert!(!p.visible(), "olayda kısa göster: boştayken gizli");
        p.apply(Event::Volume(5), t);
        assert!(p.visible(), "anlık olayda iner");
        p.config.fullscreen = Fullscreen::Never;
        assert!(!p.visible());
        assert!(!p.open(None));
        p.apply(Event::Covered(false), t);
        p.tick(ms(t, 5000));
        p.config.idle = Idle::Hide;
        assert!(!p.visible());
        p.apply(Event::DoNotDisturb(true), t);
        assert!(p.visible(), "rahatsız etme göstergesi için görünür kalır");
    }

    #[test]
    fn film_ve_oyun_tam_ekraninda_tutamac_yok_yalniz_gostergeler() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::ActiveApp("org.kde.haruna".into()), t);
        p.apply(Event::Screen(Screen::Fullscreen), t);
        assert!(p.quiet_fullscreen());
        assert!(!p.visible());
        assert!(!p.hot_zone(), "oynatıcı tam ekranında tutamaç yok");
        p.apply(Event::Notified(note(1, Urgency::Normal)), t);
        assert!(!p.visible(), "bildirim inmez");
        assert_eq!(p.unread, 1, "ama geçmişe yazılır");
        p.apply(Event::ClipboardHistory(vec!["a".into()]), t);
        p.apply(Event::ClipboardHistory(vec!["b".into(), "a".into()]), t);
        assert!(!p.visible(), "pano inmez");
        p.apply(Event::Volume(30), t);
        assert!(p.visible(), "ses iner");
        p.tick(ms(t, 5000));
        assert!(!p.visible());
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        assert!(p.visible(), "müzik başlayınca iner");
        p.tick(ms(t, 9000));
        assert!(!p.visible(), "müzik kompakt tam ekranda kendiliğinden kalmaz");
        let mut next = music(Playback::Playing);
        next.title = "Poyraz".into();
        p.apply(Event::MusicChanged(next), ms(t, 9000));
        assert!(p.visible(), "parça değişince iner");

        // Tarayıcı, medya çalmıyorken tutamaç; çalarken tutamaç yok.
        let mut p = Pulse::new(Config::default());
        p.apply(Event::ActiveApp("org.mozilla.firefox".into()), t);
        p.apply(Event::Screen(Screen::Fullscreen), t);
        assert!(!p.quiet_fullscreen());
        assert!(p.hot_zone());
        let mut video = music(Playback::Playing);
        video.player = "org.mpris.MediaPlayer2.firefox.instance_1_42".into();
        p.apply(Event::MusicChanged(video), t);
        assert!(p.quiet_fullscreen(), "tarayıcıda video tam ekran: tutamaç yok");
        p.tick(ms(t, 5000));
        assert!(!p.hot_zone());
    }

    #[test]
    fn tarayicida_tutamac_oyunda_yalniz_gostergeler() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::ActiveApp("firefox".into()), t);
        p.apply(Event::Screen(Screen::Fullscreen), t);
        assert!(!p.visible());
        assert!(p.hot_zone());
        p.apply(Event::Volume(5), t);
        assert!(p.visible(), "tam ekranda olay kısa iner");
        p.tick(ms(t, 5000));
        assert!(p.open(None));
        assert!(p.visible());
        p.close();
        p.apply(Event::Screen(Screen::Game), t);
        assert!(!p.hot_zone());
        p.apply(Event::Notified(note(9, Urgency::Normal)), t);
        assert!(!p.visible(), "oyunda bildirim inmez");
        p.apply(Event::Volume(6), t);
        assert!(p.visible(), "oyunda ses göstergesi iner");
        p.tick(ms(t, 10_000));
        assert!(!p.visible());
        p.apply(Event::Screen(Screen::Normal), t);
        assert!(p.visible());
    }

    #[test]
    fn buyutulmus_pencerede_bostaki_ada_cekilir() {
        let t = Instant::now();
        let mut p = Pulse::new(hep_goster());
        p.apply(Event::Screen(Screen::Maximized), t);
        assert!(!p.visible(), "boştayken başlığın üstünden çekilir");
        assert!(p.hot_zone());
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        p.tick(ms(t, 3000));
        assert_eq!(p.view(), View::Music);
        assert!(p.visible(), "müzik görünür kalır");
        assert!(!p.hot_zone());
        p.apply(Event::MusicGone, t);
        assert!(!p.visible());
        assert!(p.open(None));
        assert!(p.visible());
    }

    #[test]
    fn zamanlayici_bitince_bildirim_ve_baloncuk() {
        let t = Instant::now();
        let mut p = Pulse::new(hep_goster());
        p.timer_start(Duration::from_secs(60), t);
        assert_eq!(p.view(), View::Timer);
        p.apply(Event::MusicChanged(music(Playback::Playing)), t);
        p.tick(ms(t, 3000));
        assert!(p.bubble());
        p.timer_toggle(ms(t, 10_000));
        assert_eq!(p.timer.as_ref().unwrap().remaining(ms(t, 50_000)), Duration::from_secs(50));
        p.timer_toggle(ms(t, 50_000));
        assert!(p.tick(ms(t, 100_001)));
        assert!(p.timer.is_none());
        assert_eq!(p.view(), View::Notification);
        assert_eq!(p.notifications[0].summary, tr("Time is up"));
    }

    #[test]
    fn kapali_modul_olay_almaz() {
        let t = Instant::now();
        let mut c = Config::default();
        c.modules.osd = false;
        c.modules.bluetooth = false;
        let mut p = Pulse::new(c);
        assert!(!p.apply(Event::Volume(3), t));
        assert!(!p.apply(Event::DeviceConnected(Device { name: "K".into(), kind: DeviceKind::Headphones, battery: None }), t));
        assert_eq!(p.view(), View::Idle);
    }

    #[test]
    fn muzik_konumu_hesaplanir() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        let mut m = music(Playback::Playing);
        m.position_us = 10_000_000;
        p.apply(Event::MusicChanged(m), t);
        assert_eq!(p.music_position(ms(t, 2000)), 12_000_000);
        p.apply(Event::MusicSeeked(1_000_000), ms(t, 2000));
        assert_eq!(p.music_position(ms(t, 3000)), 2_000_000);
    }

    #[test]
    fn uzunluk_bilinmiyorsa_sarilamaz() {
        let mut m = music(Playback::Playing);
        assert!(m.seekable());
        m.length_us = 0;
        assert!(!m.seekable(), "uzunluk yok");
        m.length_us = 1;
        m.can_seek = false;
        assert!(!m.seekable(), "oynatıcı izin vermiyor");
    }
}
