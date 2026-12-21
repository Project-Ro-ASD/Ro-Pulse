// SPDX-License-Identifier: GPL-3.0-or-later
//! Ayarlar: `ro-pulserc`.
//!
//! Okuma sırası: `$XDG_CONFIG_DIRS` (öntanımlı `/etc/xdg`) içindeki `ro-pulserc` dağıtım varsayılanları, sonra
//! `$XDG_CONFIG_HOME/ro-pulserc` (öntanımlı `~/.config/ro-pulserc`). Kullanıcı dosyası üstte kalır.
//! Sistem Ayarları sayfası (KCM) aynı anahtarları yazar; anahtar adları `docs/CONFIG.md`'de.

use std::path::PathBuf;

use crate::ini::Ini;

macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($var:ident = $key:literal),+ $(,)? } default $def:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($var),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn key(self) -> &'static str { match self { $($name::$var => $key),+ } }
            pub fn from_key(s: &str) -> Option<Self> {
                match s.trim().to_ascii_lowercase().as_str() { $($key => Some($name::$var),)+ _ => None }
            }
        }
        impl Default for $name { fn default() -> Self { $name::$def } }
    };
}

choice!(
    /// Adanın zemini.
    Surface { Black = "black", Gray = "gray", Glass = "glass", Accent = "accent", Ro = "ro" } default Black
);
choice!(
    /// Vurgu rengi. `System`, sistemin vurgu rengini (kdeglobals) izler.
    Accent { Blue = "blue", Green = "green", Orange = "orange", Purple = "purple", Pink = "pink", System = "system" } default System
);
choice!(
    /// Müzik çalarken albüm kapağının adanın arkasına yayılması.
    Art { Off = "off", Blur = "blur", Vivid = "vivid" } default Blur
);
choice!(Shape { Pill = "pill", Soft = "soft" } default Pill);
choice!(Size { Small = "s", Normal = "m", Large = "l" } default Normal);
choice!(
    /// Kenar boyunca konum. `Free`: sürüklenerek bırakılan yer (`PositionX`).
    Position { Left = "left", Center = "center", Right = "right", Free = "free" } default Center
);
choice!(
    /// Adanın durduğu kenar.
    Edge { Top = "top", Bottom = "bottom" } default Top
);
choice!(
    /// Boştayken (gösterilecek bir şey yokken) ada.
    Idle { Show = "show", Hide = "hide" } default Show
);
choice!(
    /// Müzik varken (çalıyor ya da duraklatılmış) ada: parça başlayınca kısa göster ve küçül, ya da hep göster.
    MusicView { Brief = "brief", Always = "always" } default Brief
);
choice!(
    /// Etkin pencere ekranı kaplarken (büyütülmüş ya da tam ekran) ada.
    Fullscreen { Show = "show", Peek = "peek", Never = "never" } default Peek
);
choice!(Expand { Hover = "hover", Click = "click" } default Hover);
choice!(Animation { Spring = "spring", Smooth = "smooth", Off = "off" } default Spring);
choice!(
    /// Anlık olayların ekranda kalma süresi çarpanı.
    Duration { Short = "s", Normal = "m", Long = "l" } default Normal
);

impl Size {
    pub fn scale(self) -> f32 {
        match self {
            Size::Small => 0.875,
            Size::Normal => 1.0,
            Size::Large => 1.125,
        }
    }
}

impl Duration {
    pub fn factor(self) -> f32 {
        match self {
            Duration::Short => 0.6,
            Duration::Normal => 1.0,
            Duration::Long => 1.6,
        }
    }
}

choice!(
    /// Bir özelliğin nerede görüneceği: Pulse'ta, sistemde (Kontrol Merkezi ve Plasma'nın balon/gösterge
    /// pencereleri) ya da ikisinde. Sözleşme: `docs/PLACEMENT.md`.
    Place { Pulse = "pulse", System = "system", Both = "both" } default Pulse
);

impl Place {
    /// Pulse bu özelliği gösterir mi.
    pub fn in_pulse(self) -> bool {
        self != Place::System
    }
}

/// Kontrol Merkezi ile paylaşılan özelliklerin yeri (`[Placement]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub notifications: Place,
    pub music: Place,
    pub clipboard: Place,
    /// Ses, mikrofon, parlaklık ve klavye düzeni göstergeleri; Plasma tarafı ekran göstergesidir (OSD).
    pub osd: Place,
}

impl Placement {
    /// D-Bus'taki anahtar adlarıyla (`Placement()`), sabit sırada.
    pub fn entries(&self) -> [(&'static str, Place); 4] {
        [("notifications", self.notifications), ("music", self.music), ("clipboard", self.clipboard), ("osd", self.osd)]
    }
}

/// Modüller. Kapalı modül hiçbir sinyale abone olmaz, sekmesi görünmez. Müzik, bildirim, pano ve gösterge
/// modülleri [`Placement`]'tan türetilir (`System` = kapalı).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modules {
    pub music: bool,
    pub notifications: bool,
    /// Ses, mikrofon, parlaklık ve klavye düzeni göstergeleri.
    pub osd: bool,
    pub clipboard: bool,
    pub weather: bool,
    pub timer: bool,
    pub bluetooth: bool,
}

impl Default for Modules {
    fn default() -> Self {
        Modules { music: true, notifications: true, osd: true, clipboard: true, weather: true, timer: true, bluetooth: true }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// `false`: Pulse hiç çalışmaz (açılışta ve ayar yeniden okununca hemen çıkar).
    pub enabled: bool,
    pub surface: Surface,
    pub accent: Accent,
    pub art: Art,
    pub shape: Shape,
    pub size: Size,
    pub position: Position,
    pub edge: Edge,
    /// `Position::Free` iken adanın ortası, ekran genişliğinin kesri olarak (0–1).
    pub position_x: f32,
    /// Adanın ekranı (bağlayıcı adı); boş: birincil ekran.
    pub output: String,
    pub idle: Idle,
    pub music_view: MusicView,
    pub fullscreen: Fullscreen,
    pub expand: Expand,
    pub animation: Animation,
    pub duration: Duration,
    /// Ses göstergesinde müzik varken parça denetimleri.
    pub volume_music_controls: bool,
    /// Ekranı kaplayan pencerede ada gizlenince üstteki tutamaç çizgisinin kalma süresi (sn). Süre dolunca
    /// çizgi de tamamen kalkar; yeni bir olay adayı yeniden getirir ve süre baştan başlar.
    pub handle_secs: u32,
    pub modules: Modules,
    pub placement: Placement,
    /// Oyun sayılacak ek uygulama kimlikleri (tam ekranda ada hiç gelmez). Steam/Proton, Wine ve gamescope
    /// kendiliğinden tanınır.
    pub game_apps: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enabled: true,
            surface: Surface::default(),
            accent: Accent::default(),
            art: Art::default(),
            shape: Shape::default(),
            size: Size::default(),
            position: Position::default(),
            edge: Edge::default(),
            position_x: 0.5,
            output: String::new(),
            idle: Idle::default(),
            music_view: MusicView::default(),
            fullscreen: Fullscreen::default(),
            expand: Expand::default(),
            animation: Animation::default(),
            duration: Duration::default(),
            volume_music_controls: true,
            handle_secs: HANDLE_SECS,
            modules: Modules::default(),
            placement: Placement::default(),
            game_apps: Vec::new(),
        }
    }
}

/// Tutamaç çizgisinin öntanımlı ve en uzun kalma süresi (sn).
pub const HANDLE_SECS: u32 = 10;
pub const HANDLE_SECS_MAX: u32 = 60;

const GENERAL: &str = "General";
const MODULES: &str = "Modules";
const PLACEMENT: &str = "Placement";

impl Config {
    pub fn from_ini(ini: &Ini) -> Self {
        let d = Config::default();
        let g = |k: &str| ini.get(GENERAL, k);
        let m = |k: &str, def: bool| ini.bool(MODULES, k).unwrap_or(def);
        // Eski `[Modules] X=false` yeni ayarda "yalnız sistemde" demektir.
        let place = |k: &str| {
            ini.get(PLACEMENT, k).and_then(Place::from_key).unwrap_or(match ini.bool(MODULES, k) {
                Some(false) => Place::System,
                _ => Place::Pulse,
            })
        };
        let mut c = Config {
            enabled: ini.bool(GENERAL, "Enabled").unwrap_or(d.enabled),
            surface: g("Surface").and_then(Surface::from_key).unwrap_or(d.surface),
            accent: g("Accent").and_then(Accent::from_key).unwrap_or(d.accent),
            art: g("AlbumArt").and_then(Art::from_key).unwrap_or(d.art),
            shape: g("Shape").and_then(Shape::from_key).unwrap_or(d.shape),
            size: g("Size").and_then(Size::from_key).unwrap_or(d.size),
            position: g("Position").and_then(Position::from_key).unwrap_or(d.position),
            edge: g("Edge").and_then(Edge::from_key).unwrap_or(d.edge),
            position_x: g("PositionX")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map_or(d.position_x, |v| v.clamp(0.0, 1.0)),
            output: g("Output").map(|v| v.trim().to_owned()).unwrap_or_default(),
            idle: g("Idle").and_then(Idle::from_key).unwrap_or(d.idle),
            music_view: g("MusicView").and_then(MusicView::from_key).unwrap_or(d.music_view),
            fullscreen: g("Fullscreen").and_then(Fullscreen::from_key).unwrap_or(d.fullscreen),
            expand: g("Expand").and_then(Expand::from_key).unwrap_or(d.expand),
            animation: g("Animation").and_then(Animation::from_key).unwrap_or(d.animation),
            duration: g("EventDuration").and_then(Duration::from_key).unwrap_or(d.duration),
            volume_music_controls: ini.bool(GENERAL, "VolumeMusicControls").unwrap_or(d.volume_music_controls),
            handle_secs: g("HandleTimeout").and_then(|v| v.trim().parse::<u32>().ok()).map_or(d.handle_secs, |v| v.min(HANDLE_SECS_MAX)),
            modules: Modules {
                music: m("Music", d.modules.music),
                notifications: m("Notifications", d.modules.notifications),
                osd: m("Osd", d.modules.osd),
                clipboard: m("Clipboard", d.modules.clipboard),
                weather: m("Weather", d.modules.weather),
                timer: m("Timer", d.modules.timer),
                bluetooth: m("Bluetooth", d.modules.bluetooth),
            },
            game_apps: ini
                .get(GENERAL, "GameApps")
                .map(|v| v.split(',').map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()).collect())
                .unwrap_or_default(),
            placement: Placement {
                notifications: place("Notifications"),
                music: place("Music"),
                clipboard: place("Clipboard"),
                osd: place("Osd"),
            },
        };
        c.sync_modules();
        c
    }

    /// Yerleşimi paylaşılan modüllere yansıtır.
    pub fn sync_modules(&mut self) {
        self.modules.music = self.placement.music.in_pulse();
        self.modules.notifications = self.placement.notifications.in_pulse();
        self.modules.clipboard = self.placement.clipboard.in_pulse();
        self.modules.osd = self.placement.osd.in_pulse();
    }

    /// Adanın yeriyle ilgili anahtarlar; sürükleyip bırakınca yalnız bunlar yazılır.
    pub fn place_entries(&self) -> [(&'static str, String); 4] {
        [
            ("Position", self.position.key().to_owned()),
            ("Edge", self.edge.key().to_owned()),
            ("PositionX", self.position_x.to_string()),
            ("Output", self.output.clone()),
        ]
    }

    pub fn to_ini(&self) -> Ini {
        let mut ini = Ini::default();
        let b = |v: bool| if v { "true" } else { "false" };
        ini.set(GENERAL, "Enabled", b(self.enabled));
        ini.set(GENERAL, "Surface", self.surface.key());
        ini.set(GENERAL, "Accent", self.accent.key());
        ini.set(GENERAL, "AlbumArt", self.art.key());
        ini.set(GENERAL, "Shape", self.shape.key());
        ini.set(GENERAL, "Size", self.size.key());
        for (key, value) in self.place_entries() {
            ini.set(GENERAL, key, value);
        }
        ini.set(GENERAL, "Idle", self.idle.key());
        ini.set(GENERAL, "MusicView", self.music_view.key());
        ini.set(GENERAL, "Fullscreen", self.fullscreen.key());
        ini.set(GENERAL, "Expand", self.expand.key());
        ini.set(GENERAL, "Animation", self.animation.key());
        ini.set(GENERAL, "EventDuration", self.duration.key());
        ini.set(GENERAL, "VolumeMusicControls", b(self.volume_music_controls));
        ini.set(GENERAL, "HandleTimeout", self.handle_secs.to_string());
        ini.set(PLACEMENT, "Notifications", self.placement.notifications.key());
        ini.set(PLACEMENT, "Music", self.placement.music.key());
        ini.set(PLACEMENT, "Clipboard", self.placement.clipboard.key());
        ini.set(PLACEMENT, "Osd", self.placement.osd.key());
        ini.set(MODULES, "Weather", b(self.modules.weather));
        ini.set(MODULES, "Timer", b(self.modules.timer));
        ini.set(MODULES, "Bluetooth", b(self.modules.bluetooth));
        if !self.game_apps.is_empty() {
            ini.set(GENERAL, "GameApps", self.game_apps.join(","));
        }
        ini
    }

    /// Sistem ve kullanıcı dosyalarını okur. Dosya yoksa varsayılanlar.
    pub fn load() -> Self {
        let mut ini = Ini::default();
        for dir in system_config_dirs().into_iter().rev() {
            if let Ok(t) = std::fs::read_to_string(dir.join(FILE)) {
                ini.merge(Ini::parse(&t));
            }
        }
        if let Some(p) = user_config_path() {
            if let Ok(t) = std::fs::read_to_string(p) {
                ini.merge(Ini::parse(&t));
            }
        }
        Config::from_ini(&ini)
    }
}

pub const FILE: &str = "ro-pulserc";

/// `$XDG_CONFIG_DIRS`, önceliği yüksek olan önce.
pub fn system_config_dirs() -> Vec<PathBuf> {
    let raw = std::env::var("XDG_CONFIG_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    raw.split(':').filter(|s| !s.is_empty()).map(PathBuf::from).collect()
}

pub fn user_config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

pub fn user_config_path() -> Option<PathBuf> {
    user_config_dir().map(|d| d.join(FILE))
}

/// Hazır ayarlar (Sistem Ayarları sayfasındakilerle aynı). Varsayılanların üstüne yalnız farkları uygular.
/// Görünüm ve davranışı değiştirir; Kontrol Merkezi ile yerleşime ([`Placement`]) dokunmaz.
pub fn preset(name: &str) -> Option<Config> {
    let mut c = Config::default();
    match name {
        "default" => {}
        "simple" => {
            c.idle = Idle::Hide;
            c.art = Art::Off;
            c.size = Size::Small;
            c.animation = Animation::Smooth;
            c.duration = Duration::Short;
            c.modules.weather = false;
            c.modules.timer = false;
            c.modules.bluetooth = false;
        }
        "vivid" => {
            c.art = Art::Vivid;
            c.accent = Accent::Pink;
            c.size = Size::Large;
            c.duration = Duration::Long;
        }
        "focus" => {
            c.idle = Idle::Hide;
            c.fullscreen = Fullscreen::Never;
            c.duration = Duration::Short;
            c.modules.bluetooth = false;
        }
        "panel" => {
            c.surface = Surface::Gray;
            c.shape = Shape::Soft;
            c.position = Position::Left;
            c.expand = Expand::Click;
        }
        "glass" => {
            c.surface = Surface::Glass;
            c.accent = Accent::Green;
            c.shape = Shape::Soft;
            c.animation = Animation::Smooth;
        }
        "ro" => {
            c.surface = Surface::Ro;
            c.art = Art::Off;
        }
        "lowpower" => {
            c.animation = Animation::Off;
            c.art = Art::Off;
            c.idle = Idle::Hide;
            c.duration = Duration::Short;
            c.modules.weather = false;
        }
        _ => return None,
    }
    Some(c)
}

pub const PRESETS: &[&str] = &["default", "simple", "vivid", "focus", "panel", "glass", "ro", "lowpower"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varsayilanlar_ve_gidis_donus() {
        let c = Config::default();
        assert_eq!(Config::from_ini(&c.to_ini()), c);
        for name in PRESETS {
            let p = preset(name).unwrap();
            assert_eq!(Config::from_ini(&p.to_ini()), p, "{name}");
        }
    }

    #[test]
    fn bilinmeyen_deger_varsayilana_duser() {
        let c = Config::from_ini(&Ini::parse("[General]\nSurface=mor\nSize=l\n[Modules]\nWeather=false\n"));
        assert_eq!(c.surface, Surface::Black);
        assert_eq!(c.size, Size::Large);
        assert!(!c.modules.weather);
        assert!(c.modules.music);
    }

    #[test]
    fn eski_konum_ayari_gecerli() {
        for (key, want) in [("left", Position::Left), ("center", Position::Center), ("right", Position::Right)] {
            let c = Config::from_ini(&Ini::parse(&format!("[General]\nPosition={key}\n")));
            assert_eq!((c.position, c.edge, c.output.as_str()), (want, Edge::Top, ""));
        }
    }

    #[test]
    fn suruklenen_yer() {
        let c = Config::from_ini(&Ini::parse("[General]\nPosition=free\nPositionX=0.2534\nEdge=bottom\nOutput=HDMI-A-1\n"));
        assert_eq!((c.position, c.position_x, c.edge, c.output.as_str()), (Position::Free, 0.2534, Edge::Bottom, "HDMI-A-1"));
        assert_eq!(Config::from_ini(&c.to_ini()), c);
        assert_eq!(Config::from_ini(&Ini::parse("[General]\nPositionX=7\n")).position_x, 1.0);
        assert_eq!(Config::from_ini(&Ini::parse("[General]\nPositionX=NaN\n")).position_x, 0.5);
    }

    #[test]
    fn tutamac_suresi() {
        assert_eq!(Config::default().handle_secs, 10);
        assert_eq!(Config::default().accent, Accent::System);
        let c = Config::from_ini(&Ini::parse("[General]\nHandleTimeout=25\n"));
        assert_eq!(c.handle_secs, 25);
        assert_eq!(Config::from_ini(&Ini::parse("[General]\nHandleTimeout=900\n")).handle_secs, 60);
        assert_eq!(Config::from_ini(&Ini::parse("[General]\nHandleTimeout=abc\n")).handle_secs, 10);
    }

    #[test]
    fn yerlesim_varsayilan() {
        let c = Config::from_ini(&Ini::parse("[General]\nEnabled=true\n"));
        assert_eq!(c.placement, Placement::default());
        assert!(c.modules.music && c.modules.notifications && c.modules.clipboard && c.modules.osd);
    }

    #[test]
    fn yerlesim() {
        let c = Config::from_ini(&Ini::parse("[Placement]\nMusic=system\nOsd=both\n[Modules]\nClipboard=false\nMusic=true\n"));
        assert_eq!(c.placement.music, Place::System);
        assert!(!c.modules.music, "yalnız sistemde: Pulse göstermez");
        assert_eq!(c.placement.osd, Place::Both);
        assert!(c.modules.osd);
        assert_eq!(c.placement.clipboard, Place::System, "eski Modules=false");
        assert_eq!(c.placement.notifications, Place::Pulse);
        assert_eq!(Config::from_ini(&c.to_ini()), c);
    }
}
