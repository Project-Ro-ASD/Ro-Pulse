// SPDX-License-Identifier: GPL-3.0-or-later
//! Ro Pulse: ekranın kenarındaki canlı ada.
//!
//!   ro-pulse            normal çalışma
//!   ro-pulse --demo     KDE olmadan örnek olaylarla (müzik, ses, bildirim, pano…) dener
//!   ro-pulse --cpu      GPU yerine Rune'un CPU çizicisi (Rune bunu Linux'ta henüz yok sayar)
//!
//! `RO_PULSE_TEXT=cpu|gpu`: harflerin nerede çizileceğini elle seçer (bkz. `glyph`).

mod demo;
mod drag;
mod glyph;
mod sched;
mod style;
mod ui;
mod views;

use std::sync::Arc;

use pulse_core::dock::Anchor;
use pulse_core::{Config, Edge, Spot};
use rune::{Align, App, AppSpec, ExclusiveZone, OverlayInput, OverlayOptions, OverlaySpec, ScreenEdge, el};

use crate::ui::Ui;

/// Overlay yüzeyinin boyutu: en büyük durum (açık ada + görünmez payı, baloncuk, gölge). Saydam kalan yer
/// tıklamayı alttaki pencereye geçirir; yalnız ada (açıkken görünmez payıyla) tıklama alır.
pub const SURFACE: (f32, f32) = (style::XW + 2.0 * ui::MARGIN + 4.0, 420.0);

/// Katman yüzeylerinin ad alanı (KWin'de pencere türü), bkz. `main`.
const LAYER_NAMESPACE: &str = "dock";

/// Yüzeyin ekrandaki boyutu. "Boyut" ayarı adayı bütünüyle ölçekler (`Cx::zoom`); görünümler ölçeksiz
/// birimlerle çizer, ekranla ilgili hesaplar (yer, dışarı tıklama deliği, sürükleme) gerçek pikselle yapılır.
pub fn surface_size(c: &Config) -> (f32, f32) {
    let k = c.size.scale();
    (SURFACE.0 * k, SURFACE.1 * k)
}

/// `sw` genişliğindeki katman yüzeyinin kenarı, yaslanması ve o uçtan uzaklığı. `width`: ekranın kullanılabilir
/// genişliği, biliniyorsa.
pub fn anchor(c: &Config, width: Option<f32>, sw: f32) -> (ScreenEdge, Align, f32) {
    let spot = Spot::of(c);
    let edge = if spot.edge == Edge::Top { ScreenEdge::Top } else { ScreenEdge::Bottom };
    let (at, inset) = spot.surface(width, sw);
    let align = match at {
        Anchor::Start => Align::Start,
        Anchor::Center => Align::Center,
        Anchor::End => Align::End,
    };
    (edge, align, inset)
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

    let size = surface_size(&config);
    let (edge, align, inset) = anchor(&config, None, size.0);
    // Katman yüzeyi ad alanı "dock": KWin layer-shell yüzeyinin türünü ad alanından çıkarır ve "Masaüstünü
    // göster" kipinde masaüstü ile dock dışındaki her şeyi gizler (kwin 6.8.4 workspace.cpp,
    // breaksShowingDesktop). "dock" türü bu kipte görünür kalır ve belirince kipi bozmaz.
    let mut spec = OverlaySpec::new(LAYER_NAMESPACE, size, views::view)
        .edge(edge)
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
    let hot_state = ui::HotPlace::new(&config, None);
    let mut ui = Ui::new(config);
    ui.cpu = cpu;
    let overlay = app.overlay(spec, ui);

    // Ada gizliyken yerindeki tutamaç (minik siyah bar, bkz. Ui::hot_hover).
    let (_, align, inset) = anchor(&source_config, None, style::HANDLE_SURFACE.0);
    let hot = app.overlay(
        OverlaySpec::new(LAYER_NAMESPACE, style::HANDLE_SURFACE, ui::hot_view)
            .edge(edge)
            .align(align)
            .inset(inset)
            .interactive(true)
            .options(OverlayOptions { input: OverlayInput::All, ..OverlayOptions::default() }),
        ui::Hot { main: overlay.clone(), place: hot_state },
    );

    // Sürüklenen adanın imleci izleyen görüntüsü (bkz. drag.rs). Panellerin üstünden de geçer.
    let mut ghost = OverlaySpec::new(LAYER_NAMESPACE, (1.0, 1.0), drag::ghost_view)
        .exclusive_zone(ExclusiveZone::Ignore)
        .options(OverlayOptions { input: OverlayInput::None, ..OverlayOptions::default() });
    if cpu {
        ghost = ghost.renderer(rune::RendererKind::Cpu);
    }
    if let Some(mode) = glyph::smoothing() {
        ghost = ghost.font_smoothing(mode);
    }
    let ghost = app.overlay(ghost, drag::Ghost::default());

    let handle = overlay.clone();
    let sink: pulse_sources::Sink = Arc::new(move |msg| handle.update(move |s, _| s.on_msg(msg)));
    let sources = if demo { demo::spawn(sink) } else { pulse_sources::spawn(&source_config, sink) };
    let me = overlay.clone();
    overlay.update(move |s, _| s.attach(me, hot, ghost, sources));

    app.run();
}
