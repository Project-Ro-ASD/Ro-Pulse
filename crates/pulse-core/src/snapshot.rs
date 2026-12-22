// SPDX-License-Identifier: GPL-3.0-or-later
//! Pulse'un dışarıya (kilit ekranı) yayımlanan durumu.
//!
//! Kilit ekranı Pulse'un yüzeyini göremez (KWin kilitliyken yalnız kilit ekranını çizer). Bu yüzden adayı
//! kendisi çizer ve gereken durumu buradan alır. Arayüz: `docs/STATE.md`.
//!
//! Gizlilik: bildirim başlığı ve metni, pano ve hava hiçbir zaman burada yer almaz. Kilit isteği ile kilidin
//! tamamlanması arasında kilit ekranı açılmış olabilir; içerik hiç yayımlanmadığı için o aralıkta da sızmaz.

use std::time::Duration;

use crate::config::{Config, Position};
use crate::dock::nearest;
use crate::event::{Device, Playback, Urgency};
use crate::pulse::{Page, Pulse, View};

/// Çalan parça.
#[derive(Clone, Debug, PartialEq)]
pub struct MusicState {
    pub identity: String,
    pub title: String,
    pub artist: String,
    /// Yerel kapak dosyası; yoksa boş.
    pub art: String,
    pub playback: Playback,
    pub length_us: i64,
    /// Durumun alındığı andaki konum. Çalarken alıcı `rate` ile ilerletir.
    pub position_us: i64,
    pub rate: f64,
    pub can_next: bool,
    pub can_previous: bool,
}

/// Geri sayım.
#[derive(Clone, Debug, PartialEq)]
pub struct TimerState {
    pub total_ms: u64,
    /// Durumun alındığı anda kalan. Çalışırken alıcı geri sayar.
    pub remaining_ms: u64,
    pub running: bool,
}

/// Gösterilen bildirim kartı. Başlık ve metin bilinçli olarak yok.
#[derive(Clone, Debug, PartialEq)]
pub struct PopupState {
    pub app: String,
    pub icon: String,
    pub urgency: Urgency,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// Çizilecek görünüm.
    pub view: View,
    /// Anlık olay ve açık ada olmadan görünüm: `Music`, `Timer` ya da `Idle`.
    pub base_view: View,
    /// Pulse'un kendi yüzeyi görünür mü.
    pub visible: bool,
    pub music: Option<MusicState>,
    pub volume: u8,
    pub microphone: u8,
    pub brightness: u8,
    pub keyboard_brightness: u8,
    pub layout: String,
    /// (simge, metin)
    pub osd_text: (String, String),
    pub timer: Option<TimerState>,
    pub unread: u32,
    pub dnd: bool,
    pub popup: Option<PopupState>,
    pub device: Option<Device>,
    /// `ro-pulserc` görünüm ayarları: (anahtar, değer).
    pub style: Vec<(&'static str, &'static str)>,
}

/// Konum ve kalan süre bu kadar sapmadıkça durum değişmiş sayılmaz (yalnız zaman ilerledi).
const DRIFT: Duration = Duration::from_millis(1500);

pub fn view_name(v: View) -> &'static str {
    match v {
        View::Idle => "Idle",
        View::Intro => "Intro",
        View::Music => "Music",
        View::Timer => "Timer",
        View::Volume => "Volume",
        View::VolumeMusic => "VolumeMusic",
        View::Microphone => "Microphone",
        View::Brightness => "Brightness",
        View::KeyboardBrightness => "KeyboardBrightness",
        View::KeyboardLayout => "KeyboardLayout",
        View::OsdText => "OsdText",
        View::Clipboard => "Clipboard",
        View::Device => "Device",
        View::Notification => "Notification",
        View::Open(_) => "Open",
    }
}

pub fn page_name(p: Page) -> &'static str {
    match p {
        Page::Music => "music",
        Page::Notifications => "notifications",
        Page::Weather => "weather",
        Page::Clipboard => "clipboard",
        Page::Timer => "timer",
    }
}

/// `position` yalnız `left`, `center` ve `right` olur: serbest konum en yakınına iner.
pub fn style_of(c: &Config) -> Vec<(&'static str, &'static str)> {
    let position = if c.position == Position::Free { nearest(c.position_x) } else { c.position };
    vec![
        ("surface", c.surface.key()),
        ("accent", c.accent.key()),
        ("shape", c.shape.key()),
        ("size", c.size.key()),
        ("position", position.key()),
        ("art", c.art.key()),
        ("animation", c.animation.key()),
    ]
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            view: View::Idle,
            base_view: View::Idle,
            visible: false,
            music: None,
            volume: 0,
            microphone: 0,
            brightness: 0,
            keyboard_brightness: 0,
            layout: String::new(),
            osd_text: (String::new(), String::new()),
            timer: None,
            unread: 0,
            dnd: false,
            popup: None,
            device: None,
            style: style_of(&Config::default()),
        }
    }
}

impl Snapshot {
    /// `elapsed` sonra beklenen durum: çalan parçanın konumu ve çalışan zamanlayıcı ilerler.
    pub fn advanced(&self, elapsed: Duration) -> Snapshot {
        let mut s = self.clone();
        if let Some(m) = &mut s.music {
            if m.playback == Playback::Playing {
                m.position_us += (elapsed.as_secs_f64() * 1e6 * m.rate) as i64;
                m.position_us = if m.length_us > 0 { m.position_us.clamp(0, m.length_us) } else { m.position_us.max(0) };
            }
        }
        if let Some(t) = &mut s.timer {
            if t.running {
                t.remaining_ms = t.remaining_ms.saturating_sub(elapsed.as_millis() as u64);
            }
        }
        s
    }

    /// `newer`, bu durumdan `elapsed` sonra alınmış olsun: zamanın akışı dışında bir şey değişti mi.
    pub fn changed(&self, newer: &Snapshot, elapsed: Duration) -> bool {
        let mut expected = self.advanced(elapsed);
        let drift = DRIFT.as_micros() as i64;
        if let (Some(a), Some(b)) = (&mut expected.music, &newer.music) {
            if (a.position_us - b.position_us).abs() < drift {
                a.position_us = b.position_us;
            }
        }
        if let (Some(a), Some(b)) = (&mut expected.timer, &newer.timer) {
            if a.remaining_ms.abs_diff(b.remaining_ms) < DRIFT.as_millis() as u64 {
                a.remaining_ms = b.remaining_ms;
            }
        }
        expected != *newer
    }

    /// Ekran kilitliyken: pano göstergesi ve açık ada kilit ekranında anlamsız, kalıcı görünüme döner.
    pub fn for_lock(&self) -> Snapshot {
        let mut s = self.clone();
        if matches!(s.view, View::Clipboard | View::Open(_)) {
            s.view = s.base_view;
        }
        s
    }
}

impl Pulse {
    /// Anlık olay ve açık ada olmadan görünüm.
    pub fn base_view(&self) -> View {
        if self.music_active() {
            View::Music
        } else if self.timer.is_some() && self.config.modules.timer {
            View::Timer
        } else {
            View::Idle
        }
    }

    /// Dışarıya yayımlanacak durum (`docs/STATE.md`).
    pub fn snapshot(&self, now: std::time::Instant) -> Snapshot {
        let music = self.music.as_ref().filter(|_| self.music_active()).map(|m| MusicState {
            identity: m.identity.clone(),
            title: m.title.clone(),
            artist: m.artist.clone(),
            art: m.art.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            playback: m.playback,
            length_us: m.length_us,
            position_us: self.music_position(now),
            rate: m.rate,
            can_next: m.can_next,
            can_previous: m.can_previous,
        });
        let timer = self.timer.as_ref().filter(|_| self.config.modules.timer).map(|t| TimerState {
            total_ms: t.total.as_millis() as u64,
            remaining_ms: t.remaining(now).as_millis() as u64,
            running: t.running(),
        });
        let popup = self
            .popup_notification()
            .filter(|_| self.view() == View::Notification)
            .map(|n| PopupState { app: n.app.clone(), icon: n.icon.clone(), urgency: n.urgency });
        Snapshot {
            view: self.view(),
            base_view: self.base_view(),
            visible: self.visible(),
            music,
            volume: self.volume,
            microphone: self.microphone,
            brightness: self.brightness,
            keyboard_brightness: self.keyboard_brightness,
            layout: self.layout.clone(),
            osd_text: self.osd_text.clone(),
            timer,
            unread: self.unread as u32,
            dnd: self.dnd,
            popup,
            device: self.device.clone(),
            style: style_of(&self.config),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::event::{Event, Music, Notification};

    fn music() -> Music {
        Music {
            player: "org.mpris.MediaPlayer2.t".into(),
            identity: "T".into(),
            desktop_entry: "t".into(),
            playback: Playback::Playing,
            title: "Parça".into(),
            artist: "Sanatçı".into(),
            art: None,
            length_us: 200_000_000,
            position_us: 10_000_000,
            rate: 1.0,
            can_next: true,
            can_previous: false,
            can_seek: true,
        }
    }

    #[test]
    fn zaman_akisi_degisiklik_sayilmaz_atlama_sayilir() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::MusicChanged(music()), t);
        let a = p.snapshot(t);
        let later = t + Duration::from_secs(5);
        let b = p.snapshot(later);
        assert_eq!(b.music.as_ref().unwrap().position_us, 15_000_000);
        assert!(!a.changed(&b, Duration::from_secs(5)));
        p.apply(Event::MusicSeeked(100_000_000), later);
        let c = p.snapshot(later);
        assert!(a.changed(&c, Duration::from_secs(5)));
    }

    #[test]
    fn bildirim_icerigi_yayimlanmaz() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(
            Event::Notified(Notification {
                id: 7,
                app: "Sohbet".into(),
                icon: "chat".into(),
                summary: "Gizli başlık".into(),
                body: "Gizli metin".into(),
                actions: vec![],
                urgency: Urgency::Normal,
                time: 0,
            }),
            t,
        );
        let s = p.snapshot(t);
        assert_eq!(s.view, View::Notification);
        assert_eq!(s.popup, Some(PopupState { app: "Sohbet".into(), icon: "chat".into(), urgency: Urgency::Normal }));
        assert_eq!(s.unread, 1);
        assert!(!format!("{s:?}").contains("Gizli"));
    }

    #[test]
    fn kilitliyken_pano_ve_acik_ada_kalici_gorunume_doner() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.apply(Event::MusicChanged(music()), t);
        p.apply(Event::ClipboardHistory(vec!["a".into()]), t);
        p.apply(Event::ClipboardHistory(vec!["parola".into(), "a".into()]), t);
        let s = p.snapshot(t);
        assert_eq!(s.view, View::Clipboard);
        assert_eq!(s.for_lock().view, View::Music);
        assert!(!format!("{s:?}").contains("parola"));
        p.open(Some(Page::Notifications));
        assert_eq!(p.snapshot(t).for_lock().view, View::Music);
    }

    #[test]
    fn zamanlayici_geri_sayar() {
        let t = Instant::now();
        let mut p = Pulse::new(Config::default());
        p.timer_start(Duration::from_secs(60), t);
        let a = p.snapshot(t);
        let b = a.advanced(Duration::from_secs(10));
        assert_eq!(b.timer.as_ref().unwrap().remaining_ms, 50_000);
        assert!(!a.changed(&p.snapshot(t + Duration::from_secs(10)), Duration::from_secs(10)));
        p.timer_toggle(t + Duration::from_secs(10));
        assert!(a.changed(&p.snapshot(t + Duration::from_secs(10)), Duration::from_secs(10)));
    }
}
