// SPDX-License-Identifier: GPL-3.0-or-later
//! Veri kaynaklarından çekirdeğe giden olaylar ve taşıdıkları veriler.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
    Stopped,
}

/// Seçili oynatıcının durumu (MPRIS).
#[derive(Clone, Debug, PartialEq)]
pub struct Music {
    /// D-Bus adı, örneğin `org.mpris.MediaPlayer2.ro-music`.
    pub player: String,
    /// Oynatıcının görünen adı (`Identity`).
    pub identity: String,
    /// Oynatıcının masaüstü dosyası adı (`DesktopEntry`, ör. `firefox`, `org.kde.haruna`).
    pub desktop_entry: String,
    pub playback: Playback,
    pub title: String,
    pub artist: String,
    /// Yerel dosyaya indirilmiş kapak.
    pub art: Option<PathBuf>,
    /// Mikrosaniye.
    pub length_us: i64,
    /// Son okunan konum ve okunduğu an; şimdiki konum `Rate` ile hesaplanır.
    pub position_us: i64,
    pub rate: f64,
    pub can_next: bool,
    pub can_previous: bool,
    /// Konum değiştirilebilir (`CanSeek` ve geçerli bir `mpris:trackid`).
    pub can_seek: bool,
}

impl Music {
    /// İlerleme çubuğu sürüklenebilir: uzunluk biliniyor ve oynatıcı konum değiştirmeyi kabul ediyor.
    pub fn seekable(&self) -> bool {
        self.can_seek && self.length_us > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub id: u32,
    pub app: String,
    pub icon: String,
    pub summary: String,
    pub body: String,
    /// (anahtar, etiket) çiftleri; "default" anahtarı karta tıklamaya bağlanır, düğme olarak gösterilmez.
    pub actions: Vec<(String, String)>,
    pub urgency: Urgency,
    /// Saniye (UNIX).
    pub time: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Headphones,
    Speaker,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub kind: DeviceKind,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherDay {
    /// Kısa gün adı ("Cum").
    pub day: String,
    pub icon: String,
    pub high: Option<f32>,
    pub low: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub place: String,
    pub icon: String,
    pub condition: String,
    pub temperature: Option<f32>,
    pub feels_like: Option<f32>,
    /// "°C" ya da "°F".
    pub unit: String,
    pub days: Vec<WeatherDay>,
    pub credit: String,
    /// Verinin alındığı an (UNIX sn).
    pub fetched: u64,
}

/// Etkin pencerenin ekranla ilişkisi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    /// Pencere yok ya da küçük pencere: ada normal davranır.
    #[default]
    Normal,
    /// Büyütülmüş pencere: boştaki ada pencere başlığının üstünden çekilir; müzik, zamanlayıcı ve olaylar
    /// görünür, üst kenarda bekletince açılır.
    Maximized,
    /// Tam ekran. Yalnız medya çalmayan bir tarayıcıysa üstte tutamaç durur; başka her tam ekranda (film,
    /// oyun, oynatıcı…) tutamaç yok, ada yalnız ses/parlaklık gibi göstergelerde ve parça değişiminde iner.
    Fullscreen,
    /// Tam ekran oyun (Steam, Wine/Proton, gamescope…): `Fullscreen` gibi, tutamaç hiç yok.
    Game,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    // Müzik
    MusicChanged(Music),
    MusicGone,
    /// Oynatıcı konum atladı (`Seeked`), mikrosaniye.
    MusicSeeked(i64),

    // Plasma göstergeleri (org.kde.osdService)
    Volume(u8),
    Microphone(u8),
    Brightness(u8),
    KeyboardBrightness(u8),
    KeyboardLayout(String),
    /// Plasma'nın genel metin göstergesi (simge, metin).
    OsdText(String, String),

    // Bildirimler
    Notified(Notification),
    NotificationClosed(u32),
    /// Plasma'nın "Rahatsız etme" durumu.
    DoNotDisturb(bool),

    // Pano: en yeni önce.
    ClipboardHistory(Vec<String>),

    // Bluetooth
    DeviceConnected(Device),
    DeviceBattery(String, u8),

    // Pencere durumu.
    Screen(Screen),
    /// Etkin pencerenin uygulama kimliği (tam ekranın tarayıcı mı olduğunu anlamak için).
    ActiveApp(String),
    /// Eski arayüz (KWin betiği): `true` = tam ekran.
    Covered(bool),

    // Hava
    WeatherLoaded(Weather),
    /// Konum ya da birim değişti: eldeki rapor artık geçersiz, yenisi alınıyor.
    WeatherReset,
    WeatherFailed(String),
}
