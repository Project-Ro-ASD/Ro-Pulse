// SPDX-License-Identifier: GPL-3.0-or-later
//! Adanın ekrandaki yeri: kenar, kenar boyunca konum, ekran seçimi ve sürüklerken bırakma hesabı.
//!
//! Ölçüler mantıksal piksel. Yatayda her şey adanın ortasına göredir: ada büyüyüp küçülürken ortası yerinde
//! kalır, ekranın ucuna gelince içeri kayar. Ekranlar bağlayıcı adıyla (HDMI-A-1) tanınır; Wayland numarası
//! her takıp çıkarmada değişir.

use crate::config::{Config, Edge, Position};

/// Adanın ekranın sol ve sağ ucundan en az uzaklığı.
pub const GAP: f32 = 12.0;
/// Bırakınca sola, ortaya ya da sağa çekilme uzaklığı.
pub const SNAP: f32 = 28.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    /// Noktanın dikdörtgene uzaklığının karesi (içindeyse 0).
    fn distance(&self, (px, py): (f32, f32)) -> f32 {
        let d = |p: f32, a: f32, len: f32| if p < a { a - p } else { (p - (a + len)).max(0.0) };
        let (dx, dy) = (d(px, self.x, self.w), d(py, self.y, self.h));
        dx * dx + dy * dy
    }

    fn contains(&self, (px, py): (f32, f32)) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        (r > x && b > y).then(|| Rect::new(x, y, r - x, b - y))
    }
}

/// Bir ekran: Wayland genel adı (yalnız bu oturumda geçerli), bağlayıcı adı ve masaüstündeki yeri.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: u32,
    pub name: String,
    pub rect: Rect,
}

/// Adanın duracağı ekran: seçilen takılıysa o, değilse birincil (listenin ilki).
pub fn pick<'a>(outputs: &'a [Output], wanted: &str) -> Option<&'a Output> {
    outputs.iter().find(|o| !wanted.is_empty() && o.name == wanted).or_else(|| outputs.first())
}

/// İmlecin altındaki ekran; imleç ekranların dışındaysa en yakını.
pub fn output_at(outputs: &[Output], p: (f32, f32)) -> Option<&Output> {
    outputs
        .iter()
        .find(|o| o.rect.contains(p))
        .or_else(|| outputs.iter().min_by(|a, b| a.rect.distance(p).total_cmp(&b.rect.distance(p))))
}

/// Başka ekrana bırakınca yazılacak ekran adı. Aynı ekranda kalındıysa seçim değişmez (çıkarılmış ekranın
/// yerine birincilde duruyorsa takılınca yine oraya döner); birincile bırakılınca "birincili izle" olur.
pub fn output_choice(outputs: &[Output], current: &str, dropped: &str) -> String {
    if pick(outputs, current).is_some_and(|o| o.name == dropped) {
        current.to_owned()
    } else if outputs.first().is_some_and(|o| o.name == dropped) {
        String::new()
    } else {
        dropped.to_owned()
    }
}

/// Katman yüzeyinin yaslandığı yer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Center,
    End,
}

/// Kenar ve kenar boyunca konum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub edge: Edge,
    pub position: Position,
    /// `Position::Free` iken adanın ortası, genişliğin kesri olarak (0–1).
    pub x: f32,
}

impl Spot {
    pub fn of(c: &Config) -> Self {
        Spot { edge: c.edge, position: c.position, x: c.position_x }
    }

    /// Ekranın genişliği bilinmiyorsa serbest konum en yakın hazır konuma iner.
    fn known(self, width: Option<f32>) -> Position {
        if self.position == Position::Free && width.is_none() { nearest(self.x) } else { self.position }
    }

    /// `w` genişliğindeki adanın sol kenarı, `width` genişliğindeki alanda.
    pub fn left(&self, width: f32, w: f32) -> f32 {
        let last = (width - GAP - w).max(0.0);
        match self.position {
            Position::Left => GAP.min(last),
            Position::Center => ((width - w) / 2.0).max(0.0),
            Position::Right => last,
            Position::Free => (self.x * width - w / 2.0).clamp(GAP.min(last), last),
        }
    }

    /// `sw` genişliğindeki yüzeyin yaslanma biçimi ve o uçtan uzaklığı. Yüzey ekranın dışına taşmaz.
    pub fn surface(&self, width: Option<f32>, sw: f32) -> (Anchor, f32) {
        match self.known(width) {
            Position::Left => (Anchor::Start, 0.0),
            Position::Center => (Anchor::Center, 0.0),
            Position::Right => (Anchor::End, 0.0),
            Position::Free => {
                let width = width.unwrap_or(sw);
                (Anchor::Start, (self.x * width - sw / 2.0).clamp(0.0, (width - sw).max(0.0)).round())
            }
        }
    }

    /// Yüzeyin sol kenarı, alanın içinde.
    pub fn surface_left(&self, width: f32, sw: f32) -> f32 {
        match self.surface(Some(width), sw) {
            (Anchor::Start, inset) => inset,
            (Anchor::Center, _) => (width - sw) / 2.0,
            (Anchor::End, inset) => width - sw - inset,
        }
    }

    /// `w` genişliğindeki adanın yüzeyin içindeki sol kenarı.
    pub fn pad(&self, width: Option<f32>, sw: f32, w: f32) -> f32 {
        let last = (sw - w).max(0.0);
        let pad = match self.known(width) {
            Position::Left => GAP,
            Position::Center => last / 2.0,
            Position::Right => last - GAP,
            Position::Free => {
                let width = width.unwrap_or(sw);
                self.left(width, w) - self.surface_left(width, sw)
            }
        };
        pad.clamp(0.0, last)
    }

    /// Bırakılan yer: `island` adanın o anki dikdörtgeni, `area` ekranın kullanılabilir alanı. En yakın yatay
    /// kenara oturur; sola, ortaya ve sağa yakınsa oraya çekilir.
    pub fn drop(area: Rect, island: Rect) -> Spot {
        let edge = if island.y + island.h / 2.0 < area.y + area.h / 2.0 { Edge::Top } else { Edge::Bottom };
        let left = island.x - area.x;
        let center = left + island.w / 2.0;
        let position = if (center - area.w / 2.0).abs() <= SNAP {
            Position::Center
        } else if left <= GAP + SNAP {
            Position::Left
        } else if left + island.w >= area.w - GAP - SNAP {
            Position::Right
        } else {
            Position::Free
        };
        let x = match position {
            Position::Left => 0.0,
            Position::Center => 0.5,
            Position::Right => 1.0,
            // Dosyaya yazılan duyarlık.
            Position::Free => (center / area.w * 10_000.0).round() / 10_000.0,
        };
        Spot { edge, position, x }
    }
}

/// Serbest konumun en yakın hazır karşılığı.
pub fn nearest(x: f32) -> Position {
    if x < 1.0 / 3.0 {
        Position::Left
    } else if x > 2.0 / 3.0 {
        Position::Right
    } else {
        Position::Center
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 1280.0, y: 0.0, w: 1280.0, h: 676.0 };

    fn outs() -> Vec<Output> {
        vec![
            Output { id: 5, name: "DP-1".into(), rect: Rect::new(0.0, 0.0, 1280.0, 720.0) },
            Output { id: 9, name: "HDMI-A-1".into(), rect: Rect::new(1280.0, 0.0, 1280.0, 720.0) },
        ]
    }

    fn drop_at(x: f32, y: f32) -> Spot {
        Spot::drop(AREA, Rect::new(x - 44.0, y - 14.0, 88.0, 28.0))
    }

    #[test]
    fn en_yakin_kenar_ust_ya_da_alt() {
        assert_eq!(drop_at(1700.0, 100.0).edge, Edge::Top);
        assert_eq!(drop_at(1700.0, 330.0).edge, Edge::Top);
        assert_eq!(drop_at(1700.0, 345.0).edge, Edge::Bottom);
        // Yan kenarın dibinde de üst ya da alt.
        assert_eq!(drop_at(1281.0, 300.0).edge, Edge::Top);
        assert_eq!(drop_at(2559.0, 500.0).edge, Edge::Bottom);
    }

    #[test]
    fn uclara_ve_ortaya_cekilir() {
        assert_eq!(drop_at(1920.0 + SNAP, 5.0).position, Position::Center);
        assert_eq!(drop_at(1920.0 + SNAP + 2.0, 5.0).position, Position::Free);
        assert_eq!(drop_at(1280.0 + 44.0 + GAP + SNAP, 5.0).position, Position::Left);
        assert_eq!(drop_at(1200.0, 5.0).position, Position::Left);
        assert_eq!(drop_at(2560.0 - 44.0 - GAP - SNAP, 5.0).position, Position::Right);
        let s = drop_at(1600.0, 5.0);
        assert_eq!((s.position, s.x), (Position::Free, 0.25));
    }

    #[test]
    fn ada_ve_yuzey_ekrandan_tasmaz() {
        for position in Position::ALL {
            for i in 0..=100 {
                let s = Spot { edge: Edge::Top, position: *position, x: i as f32 / 100.0 };
                for w in [56.0, 88.0, 320.0, 368.0] {
                    let sl = s.surface_left(1280.0, 472.0);
                    assert!((0.0..=1280.0 - 472.0).contains(&sl), "{s:?}");
                    let left = sl + s.pad(Some(1280.0), 472.0, w);
                    assert!(left >= GAP - 0.01 && left + w <= 1280.0 - GAP + 0.01, "{s:?} {w}: {left}");
                    assert!((left - s.left(1280.0, w)).abs() < 0.01, "{s:?} {w}");
                }
            }
        }
    }

    #[test]
    fn birakilan_yerde_kalir() {
        let s = drop_at(1600.0, 5.0);
        assert!((s.left(AREA.w, 88.0) - (1600.0 - 44.0 - AREA.x)).abs() < 0.2);
        // Açılınca ortası yerinde.
        assert!((s.left(AREA.w, 368.0) + 184.0 - 320.0).abs() < 0.2);
    }

    #[test]
    fn genislik_bilinmeden_serbest_konum() {
        let s = Spot { edge: Edge::Top, position: Position::Free, x: 0.9 };
        assert_eq!(s.surface(None, 472.0), (Anchor::End, 0.0));
        assert_eq!(s.pad(None, 472.0, 88.0), 472.0 - 88.0 - GAP);
    }

    #[test]
    fn ekran_yoksa_birincile_duser_gelince_doner() {
        let all = outs();
        assert_eq!(pick(&all, "HDMI-A-1").unwrap().id, 9);
        assert_eq!(pick(&all, "").unwrap().name, "DP-1");
        assert_eq!(pick(&all[..1], "HDMI-A-1").unwrap().name, "DP-1");
        // Yeniden takılınca numarası değişir, adı kalır.
        let mut again = all.clone();
        again[1].id = 31;
        assert_eq!(pick(&again, "HDMI-A-1").unwrap().id, 31);
        assert_eq!(pick(&[], "HDMI-A-1"), None);
    }

    #[test]
    fn birakilan_ekran_secimi() {
        let all = outs();
        assert_eq!(output_choice(&all, "", "HDMI-A-1"), "HDMI-A-1");
        assert_eq!(output_choice(&all, "HDMI-A-1", "HDMI-A-1"), "HDMI-A-1");
        assert_eq!(output_choice(&all, "HDMI-A-1", "DP-1"), "");
        assert_eq!(output_choice(&all, "", "DP-1"), "");
        // Seçilen ekran takılı değilken birincilde kaydırmak seçimi bozmaz.
        assert_eq!(output_choice(&all[..1], "HDMI-A-1", "DP-1"), "HDMI-A-1");
    }

    #[test]
    fn imlecin_ekrani() {
        let all = outs();
        assert_eq!(output_at(&all, (1279.0, 10.0)).unwrap().id, 5);
        assert_eq!(output_at(&all, (1280.0, 10.0)).unwrap().id, 9);
        assert_eq!(output_at(&all, (3000.0, -5.0)).unwrap().id, 9);
    }
}
