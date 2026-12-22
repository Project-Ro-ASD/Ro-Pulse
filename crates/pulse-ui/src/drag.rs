// SPDX-License-Identifier: GPL-3.0-or-later
//! Adayı sürüklemek.
//!
//! Wayland'de istemci yüzeyinin ve imlecin masaüstündeki yerini bilmez, ayrıca bir yüzey sürüklenirken kendi
//! altından çekilirse koordinatlar kayar. Bu yüzden basılan ada yüzeyi yerinde ve görünmez kalır: KWin düğme
//! basılıyken hareketi, imleç başka ekrana geçse de ona yollar. Görünen, tıklama almayan ikinci bir yüzeydir
//! (hayalet); yalnız kenar boşluğu değişerek imleci izler. Bırakınca hayalet yeni yere süzülür, ada orada
//! belirince kalkar.

use std::time::{Duration, Instant};

use pulse_core::dock::{self, Rect, Spot};
use pulse_core::{Animation, Edge, Screen};
use pulse_sources::Command;
use rune::{Cx, Drag as Gesture, El, OverlayPlacement, Phase, el};

use crate::style;
use crate::ui::Ui;

/// Basılı tutarken bu kadar (px) oynamadan sürükleme başlamaz; daha azı tıklamadır.
pub const THRESHOLD: f32 = 8.0;
/// Hayalet yüzeyinde adanın çevresindeki gölge payı.
const PAD: f32 = 30.0;
/// Bırakınca yerine süzülme.
const SETTLE: Duration = Duration::from_millis(240);
const FRAME: Duration = Duration::from_millis(8);

/// Hayalet yüzeyinin durumu: sürükleme başladığındaki ada.
#[derive(Default)]
pub struct Ghost {
    pub face: Option<Box<Ui>>,
}

pub fn ghost_view(g: &Ghost, cx: &mut Cx<Ghost>) -> El {
    let root = el().key("ghost").w_full().h_full();
    match &g.face {
        Some(s) => {
            let k = s.pulse.config.size.scale();
            cx.zoom(k);
            root.child(crate::views::face(s).absolute(PAD / k, PAD / k))
        }
        None => root,
    }
}

pub struct Carry {
    /// Hayaletin bağlı olduğu ekranın köşesi.
    home: (f32, f32),
    /// Basılan yüzeyin masaüstündeki köşesi.
    origin: (f32, f32),
    /// İmlecin ada içindeki yeri.
    grab: (f32, f32),
    size: (f32, f32),
    /// Adanın masaüstündeki yeri.
    pos: (f32, f32),
    /// Bırakıldı: (nereden, nereye, ne zaman).
    settle: Option<((f32, f32), (f32, f32), Instant)>,
}

impl Carry {
    fn placement(&self) -> OverlayPlacement {
        OverlayPlacement::Rect {
            x: self.pos.0 - self.home.0 - PAD,
            y: self.pos.1 - self.home.1 - PAD,
            width: self.size.0 + 2.0 * PAD,
            height: self.size.1 + 2.0 * PAD,
        }
    }
}

/// `spot`'taki adanın masaüstündeki sol üst köşesi.
fn landing(spot: Spot, area: Rect, (w, h): (f32, f32), top: f32) -> (f32, f32) {
    let y = match spot.edge {
        Edge::Top => area.y + top,
        Edge::Bottom => area.y + area.h - top - h,
    };
    (area.x + spot.left(area.w, w), y)
}

impl Ui {
    /// Oyunda ve tam ekranda sürüklenmez; ekranlar bilinmiyorsa bırakılacak yer hesaplanamaz.
    fn can_carry(&self) -> bool {
        matches!(self.pulse.screen, Screen::Normal | Screen::Maximized) && !self.outputs.is_empty()
    }

    pub fn drag(&mut self, d: &Gesture) {
        match d.phase {
            Phase::Down => {
                self.pressed = true;
                self.hold_open();
                // Paneller değişmiş olabilir; yanıt eşik aşılmadan gelir.
                self.query_areas();
            }
            Phase::Move => {
                if self.carry.is_none() && self.pressed && (d.dx.abs() > THRESHOLD || d.dy.abs() > THRESHOLD) {
                    self.carry_start(d);
                }
                self.carry_move(d);
            }
            Phase::Up => {
                self.pressed = false;
                self.carry_move(d);
                self.carry_drop(d.cancelled());
            }
        }
    }

    fn carry_start(&mut self, d: &Gesture) {
        if !self.can_carry() || self.pulse.view() == pulse_core::View::Notification {
            self.pressed = false;
            return;
        }
        // Açık ada küçülüp imlece takılır.
        self.close();
        let k = self.pulse.config.size.scale();
        let Some(size) = style::compact_size(self.pulse.view()).map(|(w, h)| (w * k, h * k)) else { return };
        let (Some(out), Some(area)) = (self.output(), self.area_of_output()) else { return };
        let home = (out.rect.x, out.rect.y);
        let spot = Spot::of(&self.pulse.config);
        let (sw, sh) = crate::surface_size(&self.pulse.config);
        let origin = (
            area.x + spot.surface_left(area.w, sw),
            if spot.edge == Edge::Top { area.y } else { area.y + area.h - sh },
        );
        let part = |at: f32, len: f32| if len > 0.0 { (at / len).clamp(0.0, 1.0) } else { 0.5 };
        let grab = (part(d.start_x, d.w) * size.0, part(d.start_y, d.h) * size.1);
        let carry = Carry { home, origin, grab, size, pos: (0.0, 0.0), settle: None };
        if let (Some(ghost), Some(me)) = (&self.ghost, self.me.clone()) {
            let face = Box::new(self.face());
            ghost.update(move |g, _| g.face = Some(face));
            ghost.set_display(rune::DisplayTarget::Native(rune::NativeDisplayId::Wayland(out.id)));
            ghost.resize((size.0 + 2.0 * PAD, size.1 + 2.0 * PAD));
            ghost.show();
            // Hayalet ekrana gelene kadar ada görünür kalır: arada boşluk olmasın.
            ghost.after_presented(move |_, _, _| me.update(|s, _| s.hidden = s.carry.is_some()));
        }
        self.carry = Some(carry);
        self.after();
    }

    fn carry_move(&mut self, d: &Gesture) {
        let k = self.pulse.config.size.scale();
        let Some(c) = self.carry.as_mut().filter(|c| c.settle.is_none()) else { return };
        let [px, py] = d.window_point().map(|v| v * k);
        c.pos = (c.origin.0 + px - c.grab.0, c.origin.1 + py - c.grab.1);
        if let Some(ghost) = &self.ghost {
            ghost.set_placement(Some(c.placement()));
        }
    }

    fn carry_drop(&mut self, cancelled: bool) {
        let Some(c) = self.carry.as_ref().filter(|c| c.settle.is_none()) else { return };
        let (pos, size) = (c.pos, c.size);
        let pointer = (pos.0 + c.grab.0, pos.1 + c.grab.1);
        if !cancelled {
            let Some(out) = dock::output_at(&self.outputs, pointer) else { return self.carry_abort() };
            let area = self.area_of(out);
            let spot = Spot::drop(area, Rect::new(pos.0, pos.1, size.0, size.1));
            let c = &mut self.pulse.config;
            c.output = dock::output_choice(&self.outputs, &c.output, &out.name);
            (c.edge, c.position, c.position_x) = (spot.edge, spot.position, spot.x);
            pulse_sources::place::save(c);
            self.hidden = true;
            self.place();
        }
        let Some(area) = self.area_of_output() else { return self.carry_abort() };
        let to = landing(Spot::of(&self.pulse.config), area, size, style::TOP * self.pulse.config.size.scale());
        if let Some(c) = &mut self.carry {
            c.settle = Some((pos, to, Instant::now()));
        }
        self.carry_tick(Instant::now());
        self.after();
    }

    /// Bırakılan ada yerine süzülür; varınca asıl yüzey görünür.
    pub fn carry_tick(&mut self, now: Instant) {
        let still = self.pulse.config.animation == Animation::Off;
        let Some(c) = &mut self.carry else { return };
        let Some((from, to, start)) = c.settle else { return };
        let t = if still { 1.0 } else { (now.duration_since(start).as_secs_f32() / SETTLE.as_secs_f32()).min(1.0) };
        let e = 1.0 - (1.0 - t).powi(3);
        c.pos = (from.0 + (to.0 - from.0) * e, from.1 + (to.1 - from.1) * e);
        if let Some(ghost) = &self.ghost {
            ghost.set_placement(Some(c.placement()));
        }
        if t >= 1.0 {
            self.carry = None;
            self.hidden = false;
            self.landed_at = Some(now);
            self.pulse.hold(false, now);
            // Ada yeni yerinde çizildikten sonra hayalet kalkar.
            if let Some(me) = &self.me {
                me.after_presented(|s, _, _| s.ghost_hide());
            }
        }
    }

    pub fn carry_deadline(&self, now: Instant) -> Option<Instant> {
        self.carry.as_ref().and_then(|c| c.settle).map(|_| now + FRAME)
    }

    /// Sürüklerken tam ekran ya da oyun başladı, ekran değişti: ada yerinde kalır.
    pub fn carry_abort(&mut self) {
        self.pressed = false;
        if self.carry.take().is_some() {
            self.hidden = false;
            self.ghost_hide();
        }
    }

    pub fn carry_check(&mut self) {
        if self.carry.is_some() && !self.can_carry() {
            self.carry_abort();
        }
    }

    fn ghost_hide(&mut self) {
        if let Some(ghost) = self.ghost.as_ref().filter(|_| self.carry.is_none()) {
            ghost.hide();
            ghost.update(|g, _| g.face = None);
        }
    }

    pub fn query_areas(&self) {
        self.send(Command::QueryAreas(self.outputs.clone()));
    }
}
