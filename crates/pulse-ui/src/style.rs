// SPDX-License-Identifier: GPL-3.0-or-later
//! Adanın görünümü: ilk taslağın (prototype/ro-pulse-v3.html) renkleri, ölçüleri ve hareketi.
//! Ro-Theme'den bilerek bağımsız (docs/ARCHITECTURE.md §3); Ro renkleri "Ro" zemini ile seçilir.

use pulse_core::{Accent, Animation, Config, Shape, Surface, View};
use rune::{Color, Spring};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub fg: Color,
    pub dim: Color,
    pub acc: Color,
    pub on_acc: Color,
    pub warm: Color,
    pub pos: Color,
    pub neg: Color,
    pub card: Color,
    pub hover: Color,
    pub press: Color,
    pub sep: Color,
}

pub fn rgb(v: u32) -> Color {
    Color::srgb(v)
}

pub fn rgba(v: u32) -> Color {
    Color::srgba(v)
}

fn accent(a: Accent) -> Color {
    match a {
        Accent::Blue => rgb(0x3daee9),
        Accent::Green => rgb(0x5fd38a),
        Accent::Orange => rgb(0xf6a04d),
        Accent::Purple => rgb(0xb48ef0),
        Accent::Pink => rgb(0xf277a8),
        Accent::System => *system_accent().lock().unwrap_or_else(|e| e.into_inner()),
    }
}

/// Sistemin vurgu rengi, önbellekte: her çizimde dosya okunmaz. Tema değişince [`refresh_system_accent`].
fn system_accent() -> &'static std::sync::Mutex<Color> {
    static ACCENT: std::sync::OnceLock<std::sync::Mutex<Color>> = std::sync::OnceLock::new();
    ACCENT.get_or_init(|| std::sync::Mutex::new(read_system_accent()))
}

/// `kdeglobals` yeniden okunur (KDE tema/vurgu değişikliği sinyali gelince).
pub fn refresh_system_accent() {
    *system_accent().lock().unwrap_or_else(|e| e.into_inner()) = read_system_accent();
}

/// `kdeglobals`: `[General] AccentColor` (elle ya da duvar kâğıdından seçilen vurgu), yoksa renk şemasının
/// seçim rengi `[Colors:Selection] BackgroundNormal`, o da yoksa Breeze'in vurgusu.
fn read_system_accent() -> Color {
    let ini = pulse_core::config::user_config_dir()
        .and_then(|d| std::fs::read_to_string(d.join("kdeglobals")).ok())
        .map(|t| pulse_core::ini::Ini::parse(&t))
        .unwrap_or_default();
    ini.get("General", "AccentColor")
        .and_then(parse_rgb)
        .or_else(|| ini.get("Colors:Selection", "BackgroundNormal").and_then(parse_rgb))
        .unwrap_or(rgb(0x3daee9))
}

/// `r,g,b` (KConfig renk biçimi).
fn parse_rgb(v: &str) -> Option<Color> {
    let mut it = v.split(',').map(|p| p.trim().parse::<u8>().ok());
    let (r, g, b) = (it.next()??, it.next()??, it.next()??);
    Some(Color::srgb_u8(r, g, b))
}

impl Palette {
    pub fn new(c: &Config) -> Self {
        let acc = accent(c.accent);
        let (bg, fg, dim, warm, pos, neg) = match c.surface {
            Surface::Black => (rgb(0x000000), rgb(0xffffff), rgb(0xa9b0b6), rgb(0xf6a04d), rgb(0x5fd38a), rgb(0xff7b72)),
            Surface::Gray => (rgb(0x2a2e32), rgb(0xffffff), rgb(0xa9b0b6), rgb(0xf6a04d), rgb(0x5fd38a), rgb(0xff7b72)),
            Surface::Glass => (rgba(0x121416ad), rgb(0xffffff), rgb(0xb9c0c6), rgb(0xf6a04d), rgb(0x5fd38a), rgb(0xff7b72)),
            Surface::Accent => (mix(acc, rgb(0x000000), 0.4), rgb(0xffffff), rgb(0xc4cad0), rgb(0xf6a04d), rgb(0x5fd38a), rgb(0xff7b72)),
            // Ro-Theme Complementary seti (COL-18).
            Surface::Ro => (rgb(0x2b2d2f), rgb(0xedeef0), rgb(0xb4b5b9), rgb(0xf2c14e), rgb(0x6ccb8a), rgb(0xff8a80)),
        };
        Palette {
            bg,
            fg,
            dim,
            acc,
            on_acc: rgb(0x08131a),
            warm,
            pos,
            neg,
            card: fg.alpha(0.07),
            hover: fg.alpha(0.10),
            press: fg.alpha(0.16),
            sep: fg.alpha(0.15),
        }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    a.mix(b, 1.0 - t)
}

/// Adanın şekil değişimi. Kapalıysa hareket yok (anında geçiş).
pub fn spring(a: Animation) -> Option<Spring> {
    match a {
        // İlk taslaktaki yaylı hareket: ~0,45 sn, hafif taşma.
        Animation::Spring => Some(Spring::new(0.45, 0.22)),
        Animation::Smooth => Some(Spring::new(0.32, 0.0)),
        Animation::Off => None,
    }
}

pub const XW: f32 = 368.0;

/// Kompakt görünümlerin boyutu (genişlik, yükseklik). İçerik boyutlu görünümler için `None`.
pub fn compact_size(v: View) -> Option<(f32, f32)> {
    Some(match v {
        View::Idle => (88.0, 28.0),
        View::Intro => (300.0, 36.0),
        View::Music => (208.0, 36.0),
        View::Timer => (128.0, 36.0),
        View::Volume | View::Brightness | View::KeyboardBrightness => (272.0, 36.0),
        View::VolumeMusic => (320.0, 80.0),
        View::Microphone => (208.0, 36.0),
        View::KeyboardLayout => (232.0, 36.0),
        View::OsdText => (264.0, 36.0),
        View::Clipboard => (280.0, 36.0),
        View::Device => (264.0, 36.0),
        View::Notification | View::Open(_) => return None,
    })
}

/// Müziğin yanındaki sayaç baloncuğu.
pub const BUBBLE: (f32, f32) = (84.0, 36.0);

pub fn radius(c: &Config, v: View, h: f32) -> f32 {
    let big = matches!(v, View::Notification | View::Open(_) | View::VolumeMusic);
    match c.shape {
        Shape::Pill => {
            if big { 26.0 } else { (h / 2.0).min(24.0) }
        }
        Shape::Soft => {
            if big { 16.0 } else { 9.0 }
        }
    }
}

/// Gizliyken adanın yerinde duran tutamaç (siyah minik bar) ve adanın ondan büyüyüp ona küçüldüğü boyut.
pub const HANDLE: (f32, f32) = (56.0, 6.0);
/// Adanın durduğu kenardan (üst ya da alt) uzaklığı.
pub const TOP: f32 = 8.0;
/// Tutamacın kenardan uzaklığı: en dipte, pencere başlığının yazısına binmesin.
pub const HANDLE_TOP: f32 = 2.0;
/// Tutamaç yüzeyinin boyutu: bardan geniş, imleç kolay tutsun.
pub const HANDLE_SURFACE: (f32, f32) = (120.0, 14.0);
