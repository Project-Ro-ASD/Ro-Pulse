// SPDX-License-Identifier: GPL-3.0-or-later
//! Adanın görünümleri: prototype/ro-pulse-v3.html'deki durumların Rune karşılıkları.

use pulse_core::tr;
use std::time::Instant;

use pulse_core::{Art, Edge, Page, Position, View};
use pulse_sources::Command;
use rune::tok::type_;
use rune::{Color, Cx, El, SurfaceFit, col, el, row, text};

use crate::style::{self, Palette, XW};
use crate::ui::Ui;

/// Rakamlar eşit genişlikte (sayaç, yüzde).
const TNUM: [([u8; 4], u16); 1] = [(*b"tnum", 1)];
const CAPTION: rune::TextStyle = rune::TextStyle::new(11.0, 400.0);
const DISPLAY: rune::TextStyle = rune::TextStyle::new(30.0, 600.0);
const RING: rune::TextStyle = rune::TextStyle::new(20.0, 600.0);

/// Ekolayzırın sabit çubukları. Rune'da her görsel değişiklik ~65 ms CPU tuttuğundan (docs/MEASUREMENTS.md)
/// ekolayzır hareket etmez: çalarken vurgu renginde, duraklatılmışken soluk.
const EQ: [f32; 4] = [0.45, 0.9, 0.6, 1.0];

/// Adanın kendisi: zemin, köşeler, içerik. Tıklama ve sürükleme `view`'da eklenir.
fn island(s: &Ui, p: &Palette, v: View, handle: bool) -> El {
    let c = &s.pulse.config;
    let content = match v {
        _ if handle => el(),
        View::Idle => idle(s, p),
        View::Intro => intro(s, p),
        View::Music => music_compact(s, p),
        View::Timer => timer_compact(s, p),
        View::Volume => level(s, p, if s.pulse.volume == 0 { "mute" } else { "vol" }, s.pulse.volume),
        View::VolumeMusic => volume_music(s, p),
        View::Brightness => level(s, p, "sun", s.pulse.brightness),
        View::KeyboardBrightness => level(s, p, "kbdlight", s.pulse.keyboard_brightness),
        View::Microphone => microphone(s, p),
        View::KeyboardLayout => line(s, p, "kbd", &s.pulse.layout, None),
        View::OsdText => line(s, p, "info", &s.pulse.osd_text.1, None),
        View::Clipboard => clipboard_flash(s, p),
        View::Device => device(s, p),
        View::Notification => notification_card(s, p),
        View::Open(page) => open(s, p, page),
    };

    let mut island = col().key("island").fill(p.bg);
    let size = if handle { Some(style::HANDLE) } else { style::compact_size(v) };
    island = match size {
        Some((w, h)) => {
            let r = if handle { h / 2.0 } else { style::radius(c, v, h) };
            island.w(w).h(h).radius(r).clip_rounded(r)
        }
        None => island.w(XW).radius(style::radius(c, v, 100.0)).clip_rounded(style::radius(c, v, 100.0)),
    };
    island = island.shadow(6.0, 22.0, Color::BLACK.alpha(0.4));
    if let Some(spring) = style::spring(c.animation) {
        island = island.motion(spring);
    }

    // Albüm kapağı arka planı.
    let music_view = matches!(v, View::Intro | View::Music | View::VolumeMusic | View::Open(Page::Music));
    if c.art != Art::Off && music_view && s.pulse.music_active() && !handle {
        if let Some((_, back)) = s.art.as_ref().filter(|(_, t)| t.size().is_some()) {
            let dark = if c.art == Art::Vivid { 0.26 } else { 0.46 };
            island = island.child(
                el().key("art-bg").absolute(0.0, 0.0).w_full().h_full().pixels_fit(back.pixels(), SurfaceFit::Fill).child(
                    el().w_full().h_full().fill(Color::BLACK.alpha(dark)),
                ),
            );
        }
    }
    island.child(content.key(format!("{v:?}")))
}

/// Sürüklenirken imleci izleyen görüntü.
pub fn face(s: &Ui) -> El {
    island(s, &Palette::new(&s.pulse.config), s.pulse.view(), false)
}

pub fn view(s: &Ui, cx: &mut Cx<Ui>) -> El {
    let c = &s.pulse.config;
    cx.zoom(c.size.scale());
    let p = Palette::new(c);
    let v = s.pulse.view();
    let handle = s.handle_shape();
    let (w, _) = if handle { style::HANDLE } else { style::compact_size(v).unwrap_or((XW, 0.0)) };
    // Ada yüzeyde ekrandaki yerine göre durur: uçlarda yüzeyin ucuna yaslanır, ekrandan taşmaz.
    let pad = s.pad(w);
    let sw = crate::SURFACE.0;

    // Üstüne gelince açılan adada imleç çoğu zaman bir düğmenin üstüne düşer: düğmeden başlayan çekme de adayı
    // taşır. Bir öğe tek ekseni üstlenebildiği için yatayı ada, dikeyi sarmalayıcısı alır.
    let island = island(s, &p, v, handle)
        .hit()
        .click_slop(crate::drag::THRESHOLD)
        .drag_threshold(crate::drag::THRESHOLD)
        .claims_drag_axis(true)
        .on_press(|s: &mut Ui| s.press_island())
        .on_drag(|s: &mut Ui, d, _| s.drag(d));
    let mut wrap = el()
        .key("wrap")
        .drag_threshold(crate::drag::THRESHOLD)
        .claims_drag_axis(false)
        .on_drag(|s: &mut Ui, d, _| s.drag(d))
        .child(island);
    if s.pulse.bubble() && !handle {
        let (bw, _) = style::BUBBLE;
        let x = if pad + w + 8.0 + bw > sw { -bw - 8.0 } else { w + 8.0 };
        wrap = wrap.child(bubble(s, &p).absolute(x, 0.0));
    }
    // Tutamaç boyutundayken kenarın dibinde (tutamacın yerinde); büyürken yay animasyonu içeri kaydırır.
    let top = if handle { style::HANDLE_TOP } else { style::TOP };
    // İmleç bölgesi: adayla kenar arasındaki ince şerit de adaya sayılır. Ada bardan açılınca imleç kenarda kalır;
    // şerit sayılmasaydı ada "imleç dışarıda" diye kapanıp bar yeniden açılır, durmadan döngüye girerdi.
    //
    // Açıkken bölge yanlardan ve içeriye doğru görünmez bir payla büyür: payın içindeki imleç adayı açık tutar ve
    // tıklamalar adayı kapatmaz; dışarı tıklama yakalayıcısı bu bölgeyi delik olarak alır (Ui::set_area).
    let margin = if s.pulse.is_open() && !handle { crate::ui::MARGIN } else { 0.0 };
    let area = col()
        .key("hover-area")
        .pl(margin.min(pad))
        .pr(margin.min(sw - pad - w))
        .hit()
        .on_hover_change(|s: &mut Ui, over, _| s.hover(over))
        .on_layout(|s: &mut Ui, r| s.set_area(r));
    let gap = el().key("top").w_full().h(top).motion(rune::Spring::new(0.45, 0.22));
    // Hizalama, büyürken sabit kalan yere göre: solda sol kenar, sağda sağ kenar, diğerlerinde adanın ortası.
    let (ml, mr) = (margin.min(pad), margin.min(sw - pad - w));
    let (before, after) = (pad - ml, sw - pad - w - mr);
    let root = col().key("root").w_full().h_full().opacity(if s.hidden { 0.0 } else { 1.0 });
    let root = match c.position {
        Position::Left => root.items_start().pl(before),
        Position::Right => root.items_end().pr(after),
        Position::Center | Position::Free => root.items_center().pl((before - after).max(0.0)).pr((after - before).max(0.0)),
    };
    // Alt kenarda ada yukarı doğru büyür.
    if c.edge == Edge::Bottom {
        root.justify_end().child(area.pt(margin).child(wrap).child(gap))
    } else {
        root.child(area.pb(margin).child(gap).child(wrap))
    }
}

// ---------- parçalar ----------

fn icon(s: &Ui, key: &str, size: f32, color: Color) -> El {
    match s.icons.get(key).filter(|i| i.size().is_some()) {
        Some(img) => el().size(size, size).pixels_fit(img.pixels(), SurfaceFit::Fit).pixels_tint(color),
        None => el().size(size, size),
    }
}

fn named(s: &Ui, name: &str, size: f32, fallback: &str, color: Color) -> El {
    match s.named.get(name).filter(|i| i.size().is_some()) {
        Some(img) => el().size(size, size).pixels_fit(img.pixels(), SurfaceFit::Fit),
        None => icon(s, fallback, size, color),
    }
}

fn label(t: impl Into<String>, color: Color) -> El {
    text(t.into()).font(type_::LABEL).color(color)
}

fn eq(s: &Ui, p: &Palette) -> El {
    let color = if s.pulse.playing() { p.acc } else { p.dim.alpha(0.6) };
    row().key("eq").gap(2.0).h(14.0).items_end().children(EQ.iter().map(|k| el().w(2.5).h(14.0 * k).radius(1.25).fill(color)))
}

fn cover(s: &Ui, size: f32, radius: f32, p: &Palette) -> El {
    let base = el().size(size, size).radius(radius).clip_rounded(radius);
    match s.art.as_ref().filter(|(t, _)| t.size().is_some()) {
        Some((thumb, _)) => base.pixels_fit(thumb.pixels(), SurfaceFit::Fill),
        None => base.fill(p.card).center().child(icon(s, "note", size * 0.5, p.dim)),
    }
}

fn compact_row() -> El {
    row().w_full().h_full().items_center().px(12.0).gap(8.0)
}

fn dot(p: &Palette) -> El {
    el().size(6.0, 6.0).radius(3.0).fill(p.acc)
}

fn idle(s: &Ui, p: &Palette) -> El {
    let inner = if s.pulse.unread > 0 && s.pulse.config.modules.notifications {
        dot(p)
    } else if s.pulse.dnd {
        icon(s, "moon", 14.0, p.dim)
    } else {
        el().size(6.0, 6.0).radius(3.0).border(1.5, p.dim.alpha(0.7))
    };
    row().w_full().h_full().center().child(inner)
}

fn titles(s: &Ui) -> (String, String) {
    match &s.pulse.music {
        Some(m) => (m.title.clone(), m.artist.clone()),
        None => (tr("Nothing playing").into(), String::new()),
    }
}

fn intro(s: &Ui, p: &Palette) -> El {
    let (title, artist) = titles(s);
    let mut r = compact_row().child(cover(s, 22.0, 6.0, p)).child(label(title, p.fg).truncate().shrink());
    if !artist.is_empty() {
        r = r.child(label(format!("· {artist}"), p.dim).truncate().shrink());
    }
    r.child(el().grow(1.0)).child(eq(s, p))
}

fn music_compact(s: &Ui, p: &Palette) -> El {
    let (title, _) = titles(s);
    let mut r = compact_row().child(cover(s, 22.0, 6.0, p)).child(label(title, p.fg).truncate().shrink()).child(el().grow(1.0));
    if s.pulse.unread > 0 {
        r = r.child(dot(p));
    }
    r.child(eq(s, p))
}

fn mmss(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn m_ss(us: i64) -> String {
    let s = (us.max(0) / 1_000_000) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Kompakt sayaç: bir dakikadan uzunsa dakika ("4 dk"), son dakikada saniye.
fn coarse(left: u64) -> String {
    if left > 60 { format!("{} dk", left.div_ceil(60)) } else { mmss(left) }
}

fn timer_compact(s: &Ui, p: &Palette) -> El {
    let left = s.pulse.timer.as_ref().map(|t| t.remaining(Instant::now()).as_secs()).unwrap_or(0);
    compact_row().child(icon(s, "timer", 16.0, p.warm)).child(el().grow(1.0)).child(label(coarse(left), p.warm).font_features(TNUM))
}

fn bar(value: u8, p: &Palette) -> El {
    let frac = f32::from(value.min(100)) / 100.0;
    row().grow(1.0).h(5.0).radius(2.5).fill(p.fg.alpha(0.22)).clip_rounded(2.5).child(
        el().key("fill").w_frac(frac).h_full().radius(2.5).fill(p.fg).motion(rune::Spring::new(0.18, 0.0)),
    )
}

fn level(s: &Ui, p: &Palette, key: &str, value: u8) -> El {
    compact_row()
        .child(icon(s, key, 16.0, p.fg))
        .child(bar(value, p))
        .child(label(value.to_string(), p.fg).font_features(TNUM).w(32.0).align(rune::Align::End))
}

fn microphone(s: &Ui, p: &Palette) -> El {
    let off = s.pulse.microphone == 0;
    line(s, p, if off { "micoff" } else { "mic" }, if off { tr("Microphone off") } else { tr("Microphone on") }, None)
        .key(if off { "mic-off" } else { "mic-on" })
}

fn line(s: &Ui, p: &Palette, key: &str, msg: &str, tail: Option<El>) -> El {
    let mut r = compact_row().child(icon(s, key, 16.0, p.fg)).child(label(msg, p.fg).truncate().shrink().grow(1.0));
    if let Some(t) = tail {
        r = r.child(t);
    }
    r
}

fn music_buttons(s: &Ui, p: &Palette, small: bool) -> El {
    let d = if small { 28.0 } else { 32.0 };
    let playing = s.pulse.playing();
    let btn = |key: &'static str, ic: &str, cmd: Command, main: bool| {
        let (dd, fill, fg) = if main && !small { (40.0, p.acc, p.on_acc) } else { (d, Color::TRANSPARENT, p.fg) };
        row()
            .key(key)
            .size(dd, dd)
            .radius(dd / 2.0)
            .fill(fill)
            .hover_fill(if main && !small { p.acc } else { p.hover })
            .press_fill(p.press)
            .center()
            .role("button")
            .label(key)
            .on_press(move |s: &mut Ui| s.music_cmd(cmd.clone()))
            .child(icon(s, ic, if small { 15.0 } else { 18.0 }, fg))
    };
    row()
        .items_center()
        .gap(if small { 4.0 } else { 18.0 })
        .child(btn("prev", "prev", Command::Previous, false))
        .child(btn("playpause", if playing { "pause" } else { "play" }, Command::PlayPause, true))
        .child(btn("next", "next", Command::Next, false))
}

fn volume_music(s: &Ui, p: &Palette) -> El {
    let (title, _) = titles(s);
    let v = s.pulse.volume;
    col()
        .w_full()
        .h_full()
        .px(14.0)
        .gap(6.0)
        .justify_center()
        .child(row().items_center().gap(8.0).child(cover(s, 22.0, 6.0, p)).child(label(title, p.fg).truncate().shrink().grow(1.0)).child(music_buttons(s, p, true)))
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(icon(s, if v == 0 { "mute" } else { "vol" }, 16.0, p.fg))
                .child(bar(v, p))
                .child(label(v.to_string(), p.fg).font_features(TNUM).w(32.0).align(rune::Align::End)),
        )
}

/// Pano metninin gösterilen başı: tek satır, sınırlı uzunluk (satır sonu olmayan MB'larca metin çizime gitmesin).
fn preview(text: &str) -> String {
    text.lines().next().unwrap_or("").chars().take(200).collect()
}

fn clipboard_flash(s: &Ui, p: &Palette) -> El {
    let first = s.pulse.clipboard.iter().find(|c| !c.pinned).map(|c| preview(&c.text)).unwrap_or_default();
    compact_row().child(icon(s, "clip", 16.0, p.fg)).child(label(tr("Copied"), p.dim)).child(label(first, p.fg).truncate().shrink().grow(1.0))
}

fn device(s: &Ui, p: &Palette) -> El {
    let Some(d) = &s.pulse.device else { return el() };
    let key = if d.kind == pulse_core::DeviceKind::Speaker { "speaker" } else { "head" };
    let tail = d.battery.map(|b| label(format!("%{b}"), p.pos).font_features(TNUM));
    line(s, p, key, &d.name, tail)
}

fn bubble(s: &Ui, p: &Palette) -> El {
    let left = s.pulse.timer.as_ref().map(|t| t.remaining(Instant::now()).as_secs()).unwrap_or(0);
    row()
        .key("bubble")
        .size(style::BUBBLE.0, style::BUBBLE.1)
        .justify_center()
        .gap(6.0)
        .items_center()
        .radius(18.0)
        .fill(p.bg)
        .shadow(6.0, 22.0, Color::BLACK.alpha(0.4))
        .child(icon(s, "timer", 14.0, p.warm))
        .child(label(coarse(left), p.warm).font_features(TNUM))
}

// ---------- bildirim ----------

fn ago(t: u64) -> String {
    let now = pulse_core::pulse::unix_now();
    let d = now.saturating_sub(t);
    match d {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", d / 60, tr("min")),
        3600..=86_399 => format!("{} {}", d / 3600, tr("h")),
        _ => format!("{} {}", d / 86_400, tr("d")),
    }
}

fn note_box(s: &Ui, p: &Palette, n: &pulse_core::Notification, size: f32) -> El {
    let crit = n.urgency == pulse_core::Urgency::Critical;
    let tint = if crit { p.neg } else { p.acc };
    el().size(size, size)
        .radius(8.0)
        .fill(tint.alpha(0.22))
        .center()
        .child(named(s, &n.icon, size * 0.6, "bell", tint))
}

fn action_buttons(n: &pulse_core::Notification, p: &Palette, popup: bool) -> Option<El> {
    let acts: Vec<(String, String)> = n.actions.iter().filter(|(k, _)| k != "default").cloned().collect();
    if acts.is_empty() {
        return None;
    }
    let id = n.id;
    Some(row().gap(8.0).wrap().children(acts.into_iter().enumerate().map(move |(i, (key, text_))| {
        let primary = i == 0;
        row()
            .key(format!("act-{id}-{key}"))
            .h(28.0)
            .px(12.0)
            .radius(8.0)
            .center()
            .fill(if primary { p.acc } else { p.press })
            .hover_fill(if primary { p.acc } else { p.hover })
            .role("button")
            .on_press(move |s: &mut Ui| {
                s.send(Command::InvokeAction(id, key.clone()));
                if popup {
                    s.pulse.dismiss_popup();
                }
                s.pulse.remove_notification(id);
                s.after();
            })
            .child(label(text_, if primary { p.on_acc } else { p.fg }))
    })))
}

fn notification_card(s: &Ui, p: &Palette) -> El {
    let Some(n) = s.pulse.popup_notification() else { return el() };
    let id = n.id;
    let close = row()
        .key("close")
        .size(24.0, 24.0)
        .radius(12.0)
        .center()
        .hover_fill(p.hover)
        .role("button")
        .label(tr("Close"))
        .on_press(|s: &mut Ui| {
            s.pulse.dismiss_popup();
            s.after();
        })
        .child(icon(s, "x", 13.0, p.dim));
    let mut body = col()
        .grow(1.0)
        .shrink()
        .gap(2.0)
        .child(row().items_center().gap(6.0).child(label(format!("{} · {}", n.app, ago(n.time)), p.dim).truncate().shrink().grow(1.0)).child(close))
        .child(text(n.summary.clone()).font(type_::TITLE).color(p.fg).truncate());
    if !n.body.is_empty() {
        body = body.child(label(n.body.clone(), p.dim).wrap().max_h(54.0).clip_y());
    }
    if let Some(a) = action_buttons(n, p, true) {
        body = body.child(el().h(6.0)).child(a);
    }
    let _ = id;
    row().w_full().padding(12.0).gap(12.0).items_start().child(note_box(s, p, n, 32.0)).child(body)
}

// ---------- açık ada ----------

fn open(s: &Ui, p: &Palette, page: Page) -> El {
    let body = match page {
        Page::Music => music_page(s, p),
        Page::Notifications => notifications_page(s, p),
        Page::Weather => weather_page(s, p),
        Page::Clipboard => clipboard_page(s, p),
        Page::Timer => timer_page(s, p),
    };
    col().w_full().child(body.key(format!("page-{page:?}"))).child(tabs(s, p, page))
}

fn tabs(s: &Ui, p: &Palette, current: Page) -> El {
    let pages = s.pulse.pages();
    row().w_full().h(44.0).justify_center().items_center().gap(4.0).children(pages.into_iter().map(|pg| {
        let key = match pg {
            Page::Music => "note",
            Page::Notifications => "bell",
            Page::Weather => "cloud",
            Page::Clipboard => "clip",
            Page::Timer => "timer",
        };
        let on = pg == current;
        let mut b = row()
            .key(format!("tab-{pg:?}"))
            .w(40.0)
            .h(28.0)
            .radius(14.0)
            .center()
            .fill(if on { p.press } else { Color::TRANSPARENT })
            .hover_fill(p.hover)
            .role("tab")
            .on_press(move |s: &mut Ui| s.open(Some(pg)))
            .child(icon(s, key, 16.0, if on { p.fg } else { p.dim }));
        if pg == Page::Notifications && s.pulse.unread > 0 {
            b = b.child(dot(p).absolute(28.0, 3.0));
        }
        b
    }))
}

fn music_page(s: &Ui, p: &Palette) -> El {
    let (title, artist) = titles(s);
    let now = Instant::now();
    let (pos, len, seekable, player) = match &s.pulse.music {
        Some(m) => (s.pulse.music_position(now), m.length_us, m.seekable(), m.identity.clone()),
        None => (0, 0, false, String::new()),
    };
    let mut meta = col().grow(1.0).shrink().gap(1.0).child(text(title).font(type_::TITLE).color(p.fg).truncate());
    if !artist.is_empty() {
        meta = meta.child(label(artist, p.dim).truncate());
    }
    if !player.is_empty() {
        meta = meta.child(text(player).font(CAPTION).color(p.dim).truncate());
    }
    let progress = progress(s, p, pos, len, seekable);
    col()
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .child(row().items_center().gap(12.0).child(cover(s, 52.0, 12.0, p)).child(meta).child(eq(s, p)))
        .child(progress)
        .child(row().w_full().justify_center().child(music_buttons(s, p, false)))
}

/// Geçen süre, çubuk, toplam süre. Uzunluk bilinmiyorsa (canlı yayın, süre vermeyen oynatıcı) boş bir çubuk bozuk
/// görünürdü: yalnız geçen süre yazılır.
fn progress(s: &Ui, p: &Palette, pos: i64, len: i64, seekable: bool) -> El {
    let time = |t: String| text(t).font(CAPTION).color(p.dim).font_features(TNUM);
    if len <= 0 {
        return row().w_full().justify_center().child(time(format!("{} · {}", m_ss(pos), tr("Unknown length"))));
    }
    let frac = s.scrub.unwrap_or((pos as f32 / len as f32).clamp(0.0, 1.0));
    let shown = if s.scrub.is_some() { (f64::from(frac) * len as f64) as i64 } else { pos };
    let bar = row().w_full().h(5.0).radius(2.5).fill(p.fg.alpha(0.22)).clip_rounded(2.5).child(
        el().w_frac(frac).h_full().radius(2.5).fill(p.fg),
    );
    // Çubuk ince; tıklama alanı 18 pt yüksekliğinde.
    let mut track = row().key("seek").grow(1.0).h(18.0).items_center().child(bar);
    if seekable {
        track = track
            .role("slider")
            .label(tr("Track position"))
            .cursor(rune::Cursor::Pointer)
            .on_drag(|s: &mut Ui, d, _| match d.phase {
                rune::Phase::Down | rune::Phase::Move => s.scrub_to(d.x / d.w.max(1.0)),
                rune::Phase::Up => s.scrub_end(d.cancelled()),
            });
    }
    row().items_center().gap(8.0).child(time(m_ss(shown))).child(track).child(time(m_ss(len)))
}

fn notifications_page(s: &Ui, p: &Palette) -> El {
    let header_bg = p.acc.mix(rune::Color::srgb(0x213966), 0.7);
    let dnd = s.pulse.dnd;
    let header = row()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(8.0)
        .items_center()
        .fill(header_bg)
        .child(text(tr("Notifications")).font(type_::TITLE).color(Color::WHITE).grow(1.0))
        .child(
            row()
                .key("dnd")
                .h(26.0)
                .px(10.0)
                .radius(13.0)
                .gap(6.0)
                .items_center()
                .fill(if dnd { p.acc } else { Color::WHITE.alpha(0.14) })
                .role("switch")
                .checked(dnd)
                .label(tr("Do not disturb"))
                .on_press(move |s: &mut Ui| {
                    s.send(Command::SetDoNotDisturb(!dnd));
                    s.pulse.dnd = !dnd;
                    s.after();
                })
                .child(icon(s, "moon", 13.0, if dnd { p.on_acc } else { Color::WHITE }))
                .child(label(tr("Do not disturb"), if dnd { p.on_acc } else { Color::WHITE })),
        )
        .child(
            row()
                .key("clear")
                .h(26.0)
                .px(10.0)
                .radius(8.0)
                .center()
                .fill(Color::WHITE.alpha(0.14))
                .role("button")
                .on_press(|s: &mut Ui| {
                    let ids: Vec<u32> = s.pulse.notifications.iter().map(|n| n.id).collect();
                    for id in ids {
                        s.send(Command::CloseNotification(id));
                    }
                    s.pulse.clear_notifications();
                    s.after();
                })
                .child(label(tr("Clear"), Color::WHITE)),
        );

    let list = if s.pulse.notifications.is_empty() {
        col().w_full().py(24.0).items_center().child(label(tr("No notifications"), p.dim))
    } else {
        // Uygulamaya göre gruplar, sıra korunur.
        let mut groups: Vec<(String, Vec<&pulse_core::Notification>)> = Vec::new();
        for n in &s.pulse.notifications {
            match groups.iter_mut().find(|(a, _)| *a == n.app) {
                Some((_, v)) => v.push(n),
                None => groups.push((n.app.clone(), vec![n])),
            }
        }
        let mut list = col().w_full().px(12.0);
        for (app, items) in groups {
            list = list.child(
                row().pt(8.0).pb(4.0).gap(6.0).items_center().child(text(app.clone()).font(CAPTION).color(p.dim)).child(
                    row().px(6.0).radius(8.0).fill(p.card).child(text(items.len().to_string()).font(CAPTION).color(p.dim).font_features(TNUM)),
                ),
            );
            for (i, n) in items.into_iter().enumerate() {
                let id = n.id;
                let close = row()
                    .key(format!("x-{id}"))
                    .size(22.0, 22.0)
                    .radius(11.0)
                    .center()
                    .hover_fill(p.hover)
                    .role("button")
                    .label(tr("Remove"))
                    .on_press(move |s: &mut Ui| {
                        s.send(Command::CloseNotification(id));
                        s.pulse.remove_notification(id);
                        s.after();
                    })
                    .child(icon(s, "x", 12.0, p.dim));
                let mut body = col()
                    .grow(1.0)
                    .shrink()
                    .gap(2.0)
                    .child(row().items_center().child(text(ago(n.time)).font(CAPTION).color(p.dim).grow(1.0)).child(close))
                    .child(label(n.summary.clone(), p.fg).truncate())
                    .child(label(n.body.clone(), p.dim).wrap().max_h(36.0).clip_y());
                if let Some(a) = action_buttons(n, p, false) {
                    body = body.child(el().h(4.0)).child(a);
                }
                let mut item = row().key(format!("n-{id}")).w_full().py(8.0).gap(10.0).items_start().child(note_box(s, p, n, 28.0)).child(body);
                if i > 0 {
                    item = item.border_sides([1.0, 0.0, 0.0, 0.0], p.sep);
                }
                list = list.child(item);
            }
        }
        list.max_h(236.0).scroll(rune::ScrollSpec::default())
    };
    col().w_full().child(header).child(list)
}

fn weather_page(s: &Ui, p: &Palette) -> El {
    let Some(w) = &s.pulse.weather else {
        let msg = s.pulse.weather_error.clone().unwrap_or_else(|| tr("Loading the weather…").into());
        return col().w_full().padding(16.0).gap(6.0).items_center().child(icon(s, "cloud", 28.0, p.dim)).child(label(msg, p.dim).wrap().align(rune::Align::Center));
    };
    let t = |v: Option<f32>| v.map(|x| format!("{x:.0}°")).unwrap_or_else(|| "–".into());
    let mut sub = w.place.clone();
    if w.feels_like.is_some() {
        sub = format!("{sub} · hissedilen {}", t(w.feels_like));
    }
    let top = row()
        .items_center()
        .gap(12.0)
        .child(named(s, &w.icon, 34.0, "cloud", p.fg))
        .child(text(t(w.temperature)).font(DISPLAY).color(p.fg).font_features(TNUM))
        .child(col().grow(1.0).shrink().child(label(w.condition.clone(), p.fg).truncate()).child(text(sub).font(CAPTION).color(p.dim).truncate()));
    let days = row().w_full().gap(8.0).children(w.days.iter().take(4).map(|d| {
        col()
            .grow(1.0)
            .py(8.0)
            .radius(12.0)
            .fill(p.card)
            .items_center()
            .gap(3.0)
            .child(text(d.day.clone()).font(CAPTION).color(p.dim))
            .child(named(s, &d.icon, 18.0, "cloud", p.fg))
            .child(row().gap(4.0).child(label(t(d.high), p.fg).font_features(TNUM)).child(label(t(d.low), p.dim).font_features(TNUM)))
    }));
    col()
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .child(top)
        .child(days)
        .child(text(if w.credit.is_empty() { tr("KDE weather").into() } else { w.credit.clone() }).font(CAPTION).color(p.dim))
}

fn clipboard_page(s: &Ui, p: &Palette) -> El {
    let items: Vec<_> = s.pulse.clipboard.iter().take(5).cloned().collect();
    let header = row()
        .items_center()
        .child(text(tr("Clipboard")).font(type_::TITLE).color(p.fg).grow(1.0))
        .child(
            row()
                .key("clip-clear")
                .h(26.0)
                .px(10.0)
                .radius(8.0)
                .center()
                .fill(p.press)
                .hover_fill(p.hover)
                .role("button")
                .on_press(|s: &mut Ui| {
                    s.send(Command::ClearClipboard);
                    s.pulse.clear_clipboard();
                    s.after();
                })
                .child(label(tr("Clear"), p.fg)),
        );
    let mut list = col().w_full().gap(4.0);
    if items.is_empty() {
        list = list.child(row().w_full().py(16.0).justify_center().child(label(tr("Clipboard is empty"), p.dim)));
    }
    for (i, item) in items.into_iter().enumerate() {
        let taken = s.taken.as_ref().is_some_and(|(t, _)| *t == item.text);
        let first_line = preview(&item.text);
        let text_take = item.text.clone();
        let text_pin = item.text.clone();
        list = list.child(
            row()
                .key(format!("clip-{i}"))
                .w_full()
                .h(34.0)
                .pl(10.0)
                .pr(4.0)
                .gap(6.0)
                .radius(8.0)
                .items_center()
                .fill(if taken { p.pos.alpha(0.22) } else { p.card })
                .hover_fill(p.hover)
                .role("button")
                .on_press(move |s: &mut Ui| s.take_clip(text_take.clone()))
                .child(label(if taken { tr("Copied again").to_owned() } else { first_line }, p.fg).truncate().shrink().grow(1.0))
                .child(
                    row()
                        .key(format!("pin-{i}"))
                        .size(26.0, 26.0)
                        .radius(13.0)
                        .center()
                        .hover_fill(p.hover)
                        .role("button")
                        .label(tr("Pin"))
                        .on_press(move |s: &mut Ui| {
                            s.pulse.toggle_pin(&text_pin);
                            s.after();
                        })
                        .child(icon(s, "pin", 13.0, if item.pinned { p.acc } else { p.dim })),
                ),
        );
    }
    col().w_full().padding(12.0).gap(10.0).child(header).child(list)
}

fn timer_page(s: &Ui, p: &Palette) -> El {
    let now = Instant::now();
    let (left, running, frac) = match &s.pulse.timer {
        Some(t) => (t.remaining(now).as_secs(), t.running(), t.fraction(now)),
        None => (0, false, 1.0),
    };
    let has = s.pulse.timer.is_some();
    let chip = |m: u64| {
        row()
            .key(format!("t{m}"))
            .h(28.0)
            .px(12.0)
            .radius(8.0)
            .center()
            .fill(p.press)
            .hover_fill(p.hover)
            .role("button")
            .on_press(move |s: &mut Ui| {
                s.pulse.timer_start(std::time::Duration::from_secs(m * 60), Instant::now());
                s.after();
            })
            .child(label(format!("{m} {}", tr("min")), p.fg))
    };
    let big = text(if has { mmss(left) } else { "00:00".into() }).font(RING).color(if has { p.warm } else { p.dim }).font_features(TNUM);
    let ring = el()
        .size(88.0, 88.0)
        .radius(44.0)
        .border(4.0, p.sep)
        .center()
        .child(el().absolute(0.0, 0.0).size(88.0, 88.0).radius(44.0).border(4.0, p.warm).opacity(if has { 0.35 + 0.65 * frac } else { 0.0 }))
        .child(big);
    let mut controls = col().gap(10.0).child(row().gap(6.0).wrap().child(chip(1)).child(chip(5)).child(chip(10)).child(chip(25)));
    if has {
        controls = controls.child(
            row()
                .gap(6.0)
                .child(
                    row()
                        .key("t-toggle")
                        .h(28.0)
                        .px(12.0)
                        .radius(8.0)
                        .center()
                        .fill(p.acc)
                        .role("button")
                        .on_press(|s: &mut Ui| {
                            s.pulse.timer_toggle(Instant::now());
                            s.after();
                        })
                        .child(label(if running { tr("Pause") } else { tr("Resume") }, p.on_acc)),
                )
                .child(
                    row()
                        .key("t-cancel")
                        .h(28.0)
                        .px(12.0)
                        .radius(8.0)
                        .center()
                        .fill(p.press)
                        .role("button")
                        .on_press(|s: &mut Ui| {
                            s.pulse.timer_cancel();
                            s.after();
                        })
                        .child(label(tr("Cancel"), p.fg)),
                ),
        );
    }
    row().w_full().padding(12.0).gap(16.0).items_center().child(ring).child(controls)
}

