// SPDX-License-Identifier: GPL-3.0-or-later
//! Ro Pulse: ekranın üst ortasındaki canlı ada.
//!
//!   ro-pulse            normal çalışma
//!   ro-pulse --demo     KDE olmadan örnek olaylarla (müzik, ses, bildirim, pano…) dener
//!   ro-pulse --cpu      GPU yerine Rune'un CPU çizicisi (Rune bunu Linux'ta henüz yok sayar)
//!
//! `RO_PULSE_TEXT=cpu|gpu`: harflerin nerede çizileceğini elle seçer (bkz. `glyph`).

mod demo;
mod glyph;
mod sched;
mod style;
mod ui;
mod views;

use std::sync::Arc;

use pulse_core::{Config, Position};
use rune::{Align, App, AppSpec, OverlayHandle, OverlayInput, OverlayOptions, OverlaySpec, el};

use crate::ui::Ui;

/// Overlay yüzeyinin boyutu: en büyük durum (açık ada + görünmez payı, baloncuk, gölge). Saydam kalan yer
/// tıklamayı alttaki pencereye geçirir; yalnız ada (açıkken görünmez payıyla) tıklama alır.
const SURFACE: (f32, f32) = (style::XW + 2.0 * ui::MARGIN + 4.0, 420.0);

/// Katman yüzeylerinin ad alanı (KWin'de pencere türü), bkz. `main`.
const LAYER_NAMESPACE: &str = "dock";

pub fn surface_size(c: &Config) -> (f32, f32) {
    let k = c.size.scale();
    (SURFACE.0 * k, SURFACE.1 * k)
}

pub fn place(me: &OverlayHandle<Ui>, c: &Config) {
    let (align, inset) = match c.position {
        Position::Left => (Align::Start, 12.0),
        Position::Center => (Align::Center, 0.0),
        Position::Right => (Align::End, 12.0),
    };
    me.set_align(align, inset);
    me.resize(surface_size(c));
}

/// Kendini yeniden başlatır (modül kümesi değişince).
pub fn restart() {
    use std::os::unix::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let err = std::process::Command::new(exe).args(std::env::args().skip(1)).exec();
        eprintln!("ro-pulse: yeniden başlatılamadı: {err}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let cpu = args.iter().any(|a| a == "--cpu");
    if args.iter().any(|a| a == "--restore-plasma") {
        // ro-pulse.service ExecStopPost: Pulse kapandı ya da çöktü, Plasma'nın göstergesini geri ver.
        pulse_sources::plasma_osd::release();
        return;
    }
    let config = Config::load();
    if !config.enabled {
        // Sistem Ayarları'ndan kapatıldı: hiç başlamadan çık (systemd yeniden başlatmaz, çıkış başarılı).
        eprintln!("ro-pulse: Sistem Ayarları'ndan kapatılmış (ro-pulserc Enabled=false), çıkılıyor");
        pulse_sources::plasma_osd::release();
        return;
    }
    if !demo {
        pulse_sources::plasma_osd::apply(config.placement.osd);
    }

    let mut app = App::new(AppSpec::new("Ro Pulse", (1.0, 1.0), || (), |_: &(), _| el())).windowless();

    let (align, inset) = match config.position {
        Position::Left => (Align::Start, 12.0),
        Position::Center => (Align::Center, 0.0),
        Position::Right => (Align::End, 12.0),
    };
    // Katman yüzeyi ad alanı "dock": KWin layer-shell yüzeyinin türünü ad alanından çıkarır ve "Masaüstünü
    // göster" kipinde masaüstü ile dock dışındaki her şeyi gizler (kwin 6.8.4 workspace.cpp,
    // breaksShowingDesktop). "dock" türü bu kipte görünür kalır ve belirince kipi bozmaz.
    let mut spec = OverlaySpec::new(LAYER_NAMESPACE, surface_size(&config), views::view)
        .align(align)
        .inset(inset)
        .options(OverlayOptions { input: OverlayInput::Regions, ..OverlayOptions::default() })
        .setup(|s: &mut Ui, waker| s.setup(waker))
        .outside("ro-pulse-outside", |s: &mut Ui, _, _| s.close())
        .on_displays(|s: &mut Ui, _, displays, _| {
            if !displays.is_empty() {
                s.surface_lost(std::time::Duration::from_millis(500));
            }
        })
        .on_availability(|s: &mut Ui, availability, _| {
            if availability == rune::Availability::Unavailable {
                s.surface_lost(std::time::Duration::from_secs(2));
            }
        })
        // Delik (açık ada + görünmez pay) overlay'in kendi koordinatlarında verilir.
        .outside_hole_frame(rune::OutsideHoleFrame::Overlay);
    if cpu {
        spec = spec.renderer(rune::RendererKind::Cpu);
    }
    if let Some(mode) = glyph::smoothing() {
        spec = spec.font_smoothing(mode);
    }
    let source_config = config.clone();
    let mut ui = Ui::new(config);
    ui.cpu = cpu;
    let overlay = app.overlay(spec, ui);

    // Ada gizliyken üst ortadaki tutamaç (minik siyah bar, bkz. Ui::hot_hover).
    let hot = app.overlay(
        OverlaySpec::new(LAYER_NAMESPACE, style::HANDLE_SURFACE, ui::hot_view)
            .align(align)
            .inset(inset)
            .interactive(true)
            .options(OverlayOptions { input: OverlayInput::All, ..OverlayOptions::default() }),
        ui::Hot { main: overlay.clone() },
    );

    let handle = overlay.clone();
    let sink: pulse_sources::Sink = Arc::new(move |msg| handle.update(move |s, _| s.on_msg(msg)));
    let sources = if demo { demo::spawn(sink) } else { pulse_sources::spawn(&source_config, sink) };
    let me = overlay.clone();
    overlay.update(move |s, _| s.attach(me, hot, sources));

    app.run();
}
