//! Ro Pulse: bellek denemesi (spike).
//!
//! Ekranın üst ortasında Wayland katman yüzeyi açar ve ilk taslaktaki adayı çizer: boşta hap, müzik kompakt
//! ve açık müzik görünümü. Amaç gerçek veri değil, Rune ile bu yüzeyin ne kadar bellek ve CPU tuttuğunu
//! ölçmek (docs/MEASUREMENTS.md).
//!
//! Kullanım:
//!   ro-pulse                 boşta hap; tıklayınca müzik ↔ açık görünüm
//!   ro-pulse --demo          her 2 sn'de bir durum değiştirir (boşta → müzik → açık → müzik → …)
//!   ro-pulse --cpu           GPU yerine Rune'un CPU çizicisi

use std::time::Duration;

use rune::tok::type_;
use rune::{App, AppSpec, Color, Cx, El, OverlayInput, OverlayOptions, OverlaySpec, Spring, col, el, row, text};

/// İlk taslaktaki yaylı hareket: ~0,45 sn, hafif taşma.
const ISLAND_SPRING: Spring = Spring::new(0.45, 0.22);

const BLACK: u32 = 0x000000;
const WHITE: u32 = 0xffffff;
const DIM: u32 = 0xa9b0b6;
const ACCENT: u32 = 0x3daee9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Idle,
    Music,
    Expanded,
}

struct Island {
    mode: Mode,
    title: &'static str,
    artist: &'static str,
}

impl Island {
    fn new() -> Self {
        Self { mode: Mode::Idle, title: "Gece Vapuru", artist: "Kıyı Orkestrası" }
    }

    fn press(&mut self) {
        self.mode = match self.mode {
            Mode::Idle | Mode::Expanded => Mode::Music,
            Mode::Music => Mode::Expanded,
        };
    }

    fn step(&mut self, n: u64) {
        self.mode = match n % 4 {
            0 => Mode::Idle,
            1 | 3 => Mode::Music,
            _ => Mode::Expanded,
        };
    }
}

fn c(rgb: u32) -> Color {
    Color::srgb(rgb)
}

fn cover(size: f32, radius: f32) -> El {
    el().size(size, size).radius(radius).fill(c(0x7b3fa0))
}

fn eq_bars() -> El {
    let bar = |h: f32| el().size(2.5, h).radius(1.25).fill(c(ACCENT));
    row().gap(2.0).items_center().child(bar(6.0)).child(bar(12.0)).child(bar(9.0)).child(bar(13.0))
}

fn compact(s: &Island) -> El {
    row()
        .key("compact")
        .w_full()
        .h_full()
        .items_center()
        .px(12.0)
        .gap(8.0)
        .child(cover(22.0, 6.0))
        .child(text(s.title).font(type_::LABEL).color(c(WHITE)).truncate())
        .child(el().grow(1.0))
        .child(eq_bars())
}

fn expanded(s: &Island) -> El {
    let button = |d: f32, fill: u32| el().size(d, d).radius(d / 2.0).fill(c(fill));
    col()
        .key("expanded")
        .w_full()
        .px(12.0)
        .py(12.0)
        .gap(12.0)
        .child(
            row()
                .items_center()
                .gap(12.0)
                .child(cover(52.0, 12.0))
                .child(
                    col()
                        .gap(2.0)
                        .child(text(s.title).font(type_::TITLE).color(c(WHITE)))
                        .child(text(s.artist).font(type_::LABEL).color(c(DIM))),
                )
                .child(el().grow(1.0))
                .child(eq_bars()),
        )
        .child(
            row()
                .w_full()
                .h(5.0)
                .radius(2.5)
                .fill(Color::srgba(0xffffff38))
                .child(el().w(150.0).h_full().radius(2.5).fill(c(WHITE))),
        )
        .child(
            row()
                .w_full()
                .justify_center()
                .items_center()
                .gap(18.0)
                .child(button(28.0, 0x2a2d30))
                .child(button(40.0, ACCENT))
                .child(button(28.0, 0x2a2d30)),
        )
}

fn view(s: &Island, _: &mut Cx<Island>) -> El {
    let (w, h, r) = match s.mode {
        Mode::Idle => (88.0, 28.0, 14.0),
        Mode::Music => (208.0, 36.0, 18.0),
        Mode::Expanded => (368.0, 176.0, 26.0),
    };
    let content = match s.mode {
        Mode::Idle => el(),
        Mode::Music => compact(s),
        Mode::Expanded => expanded(s),
    };
    let island = col()
        .key("island")
        .w(w)
        .h(h)
        .radius(r)
        .fill(c(BLACK))
        .clip_rounded(r)
        .motion(ISLAND_SPRING)
        .hit()
        .on_press(|s: &mut Island| s.press())
        .child(content);
    col().key("root").w_full().h_full().items_center().child(el().h(8.0)).child(island)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let cpu = args.iter().any(|a| a == "--cpu");
    eprintln!("ro-pulse: pid {} ({} çizici)", std::process::id(), if cpu { "CPU" } else { "GPU" });

    let mut app = App::new(AppSpec::new("Ro Pulse", (1.0, 1.0), || (), |_: &(), _| el())).windowless();

    let mut spec = OverlaySpec::new("ro-pulse", (420.0, 240.0), view)
        .options(OverlayOptions { input: OverlayInput::Regions, ..OverlayOptions::default() });
    if cpu {
        spec = spec.renderer(rune::RendererKind::Cpu);
    }
    let overlay = app.overlay(spec, Island::new());
    overlay.show();

    if demo {
        let handle = overlay.clone();
        std::thread::spawn(move || {
            let mut n = 0u64;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                n += 1;
                handle.update(move |s, _| s.step(n));
            }
        });
    }

    app.run();
}
