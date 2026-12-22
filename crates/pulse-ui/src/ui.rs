// SPDX-License-Identifier: GPL-3.0-or-later
//! Adanın arayüz durumu: çekirdek + kaynak komutları + görsel önbellek + uyandırıcı.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use pulse_core::{Animation, Config, Edge, Expand, Output, Page, Pulse, Rect, Spot, View, dock};
use pulse_sources::{Command, Control, Msg, Sources};
use rune::{Color, Cx, El, Image, ImageCache, ImageLimits, OverlayHandle, col, el};

use crate::drag::{Carry, Ghost};
use crate::sched::Sched;

/// Önceden yüklenen simgeler (freedesktop adı → yedek adlar).
pub const ICONS: &[(&str, &[&str])] = &[
    ("play", &["media-playback-start-symbolic", "media-playback-start"]),
    ("pause", &["media-playback-pause-symbolic", "media-playback-pause"]),
    ("next", &["media-skip-forward-symbolic", "media-skip-forward"]),
    ("prev", &["media-skip-backward-symbolic", "media-skip-backward"]),
    ("vol", &["audio-volume-high-symbolic", "audio-volume-high"]),
    ("mute", &["audio-volume-muted-symbolic", "audio-volume-muted"]),
    ("mic", &["audio-input-microphone-symbolic", "audio-input-microphone"]),
    ("micoff", &["microphone-sensitivity-muted-symbolic", "audio-input-microphone-muted"]),
    ("sun", &["display-brightness-symbolic", "brightness-high", "display-brightness"]),
    ("kbdlight", &["input-keyboard-brightness-symbolic", "input-keyboard"]),
    ("kbd", &["input-keyboard-symbolic", "input-keyboard"]),
    ("clip", &["edit-paste-symbolic", "edit-paste"]),
    ("head", &["audio-headphones-symbolic", "audio-headphones"]),
    ("speaker", &["audio-speakers-symbolic", "audio-speakers"]),
    ("bell", &["preferences-desktop-notification-bell-symbolic", "notifications", "preferences-desktop-notification"]),
    ("moon", &["notifications-disabled-symbolic", "notifications-disabled"]),
    ("timer", &["chronometer-symbolic", "chronometer"]),
    ("note", &["folder-music-symbolic", "audio-x-generic"]),
    ("cloud", &["weather-few-clouds-symbolic", "weather-few-clouds"]),
    ("x", &["window-close-symbolic", "window-close"]),
    ("pin", &["pin-symbolic", "window-pin"]),
    ("info", &["dialog-information-symbolic", "dialog-information"]),
];

/// Ada gizliyken (büyütülmüş pencerede boşta, tam ekranda) üst ortada duran tutamaç: minik siyah bar.
/// Üstüne gelince kısa bir beklemeyle ya da tıklayınca ada bu bardan büyüyerek açılır.
pub struct Hot {
    pub main: OverlayHandle<Ui>,
    pub place: HotPlace,
}

/// Tutamağın kendi yüzeyindeki yeri: adanın durduğu yerle aynı hizada.
#[derive(Clone, Copy, PartialEq)]
pub struct HotPlace {
    pad: f32,
    bottom: bool,
}

impl HotPlace {
    pub fn new(c: &Config, width: Option<f32>) -> Self {
        let pad = Spot::of(c).pad(width, crate::style::HANDLE_SURFACE.0, crate::style::HANDLE.0);
        HotPlace { pad, bottom: c.edge == Edge::Bottom }
    }
}

pub fn hot_view(s: &Hot, _: &mut Cx<Hot>) -> El {
    let (w, h) = crate::style::HANDLE;
    let gap = el().h(crate::style::HANDLE_TOP);
    let bar = el().key("handle").w(w).h(h).radius(h / 2.0).fill(Color::BLACK).border(1.0, Color::WHITE.alpha(0.22));
    let root = col()
        .key("hot")
        .w_full()
        .h_full()
        .items_start()
        .pl(s.place.pad)
        .hit()
        .on_hover_change(|h: &mut Hot, over, _| h.main.update(move |s, _| s.hot_hover(over)))
        .on_press(|h: &mut Hot| h.main.update(|s, _| s.hot_press()));
    if s.place.bottom { root.justify_end().child(bar).child(gap) } else { root.child(gap).child(bar) }
}

/// Tutamağın üstünde bekleme süresi (yanlışlıkla açılmasın; tutamaç zaten açık bir hedef).
const HOT_DWELL: Duration = Duration::from_millis(150);
/// Görünürken: tutamaç boyutunda bir kare, sonra yay animasyonuyla asıl boyuta.
const EMERGE: Duration = Duration::from_millis(50);
/// Gizlenirken: tutamaç boyutuna küçülme süresi (yay ~0,45 sn), sonra yüzey kalkar.
const RETREAT: Duration = Duration::from_millis(450);
/// Açık adadan (görünmez payıyla birlikte) imleç çıkınca küçülmeden önce bekleme. İmleç bu sürede dönerse
/// küçülme iptal olur.
const CLOSE_DELAY: Duration = Duration::from_millis(1500);
/// Açık adanın çevresindeki görünmez pay: içindeki imleç ve tıklamalar adayı kapatmaz, dışına tıklamak kapatır.
pub const MARGIN: f32 = 50.0;
/// Bundan çok pikselli kapak çözülmez (çözülmüş hali bellekte 64 MB); müzik kapaksız gösterilir.
const ART_SOURCE_PIXELS: u64 = 4096 * 4096;
/// Zemindeki kapağın en uzun kenarı (piksel).
const ART_BACKGROUND: f32 = 1024.0;

pub struct Ui {
    pub pulse: Pulse,
    pub sources: Option<Sources>,
    pub me: Option<OverlayHandle<Ui>>,
    sched: Option<Sched>,
    pub cache: Option<ImageCache>,
    pub icons: HashMap<&'static str, Image>,
    /// Bildirim uygulama simgeleri ve hava simgeleri (ad → görsel).
    pub named: HashMap<String, Image>,
    art_path: Option<PathBuf>,
    /// (küçük kapak, zemindeki büyük kapak)
    pub art: Option<(Image, Image)>,
    shown: bool,
    hover_open_at: Option<Instant>,
    hover_close_at: Option<Instant>,
    weather_asked: bool,
    /// Pano öğesine tıklanınca kısa süre "alındı".
    pub taken: Option<(String, Instant)>,
    pub cpu: bool,
    hot: Option<OverlayHandle<Hot>>,
    hot_shown: bool,
    hot_open_at: Option<Instant>,
    /// Tutamacın kalkacağı an (ayardaki süre); imleç üstündeyken `None`.
    hot_until: Option<Instant>,
    /// Tutamacın süresi doldu: ada yeniden görünene kadar gelmez.
    hot_spent: bool,
    hot_over: bool,
    /// Açık ada + görünmez pay (overlay koordinatlarında), dışarı tıklama yakalayıcısının deliği.
    area: Option<[f32; 4]>,
    /// Yakalayıcıya en son verilen delik; `None`: yakalayıcı yok.
    outside: Option<[f32; 4]>,
    /// Ada tutamaçtan büyüyor / tutamağa küçülüyor.
    emerge_until: Option<Instant>,
    retreat_until: Option<Instant>,
    /// Son kapanış: hemen ardından tutamaç tetiklenmez (imleç tepede kaldıysa aç-kapa döngüsü olmasın).
    closed_at: Option<Instant>,
    /// Ekran gidip geldiğinde yüzeyi yeniden açma anı (bkz. surface_lost).
    reshow_at: Option<Instant>,
    /// Takılı ekranlar (ilki birincil) ve panellerden kalan alanları.
    pub outputs: Vec<Output>,
    areas: HashMap<String, Rect>,
    /// Yüzeylerin bağlandığı ekran.
    display: Option<u32>,
    pub ghost: Option<OverlayHandle<Ghost>>,
    /// Sürüklenen ada (bkz. drag.rs); `hidden`: asıl yüzey bu sırada boş çizilir.
    pub carry: Option<Carry>,
    pub hidden: bool,
    pub pressed: bool,
    /// Sürüklenen adanın yerine oturduğu an.
    pub landed_at: Option<Instant>,
    /// Müzik çubuğu sürükleniyor: bırakılınca gidilecek yer (0..1).
    pub scrub: Option<f32>,
}

/// Bildirimi gönderen program simge adına her şeyi yazabilir. Tema simgelerinin adı ASCII'dir; rune adın
/// uzantısını bayt sayarak kestiği için "ğabc" gibi bir ad bütün adayı çökertiyordu.
fn usable_icon_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 4096 && (name.starts_with('/') || name.is_ascii())
}

impl Ui {
    pub fn new(config: Config) -> Self {
        Ui {
            pulse: Pulse::new(config),
            sources: None,
            me: None,
            sched: None,
            cache: None,
            icons: HashMap::new(),
            named: HashMap::new(),
            art_path: None,
            art: None,
            shown: false,
            hover_open_at: None,
            hover_close_at: None,
            weather_asked: false,
            taken: None,
            cpu: false,
            hot: None,
            hot_shown: false,
            hot_open_at: None,
            hot_until: None,
            hot_spent: false,
            hot_over: false,
            area: None,
            outside: None,
            emerge_until: None,
            retreat_until: None,
            closed_at: None,
            reshow_at: None,
            outputs: Vec::new(),
            areas: HashMap::new(),
            display: None,
            ghost: None,
            carry: None,
            hidden: false,
            pressed: false,
            landed_at: None,
            scrub: None,
        }
    }

    pub fn attach(&mut self, me: OverlayHandle<Ui>, hot: OverlayHandle<Hot>, ghost: OverlayHandle<Ghost>, sources: Sources) {
        self.sched = Some(Sched::start(me.clone()));
        self.me = Some(me);
        self.hot = Some(hot);
        self.ghost = Some(ghost);
        self.sources = Some(sources);
        self.after();
    }

    /// Overlay'in ilk kurulumu: görsel önbelleği ve simgeler.
    pub fn setup(&mut self, waker: rune::Waker) {
        let cache = ImageCache::new(waker);
        for (key, names) in ICONS {
            self.icons.insert(key, cache.themed_icon(names, None, 18.0, 2.0));
        }
        self.cache = Some(cache);
    }

    pub fn send(&self, cmd: Command) {
        if let Some(s) = &self.sources {
            s.send(cmd);
        }
    }

    fn named_icon(&mut self, name: &str, size: f32) {
        if !usable_icon_name(name) || self.named.contains_key(name) {
            return;
        }
        if let Some(cache) = &self.cache {
            let img = if name.starts_with('/') { cache.file(name, size, 2.0) } else { cache.themed_icon(&[name], None, size, 2.0) };
            self.named.insert(name.to_owned(), img);
        }
    }

    // ---------- gelen iletiler ----------

    pub fn on_msg(&mut self, msg: Msg) {
        let now = Instant::now();
        match msg {
            Msg::Event(e) => {
                if let pulse_core::Event::Notified(n) = &e {
                    let icon = n.icon.clone();
                    self.named_icon(&icon, 32.0);
                }
                if let pulse_core::Event::WeatherLoaded(w) = &e {
                    let icons: Vec<String> = std::iter::once(w.icon.clone()).chain(w.days.iter().map(|d| d.icon.clone())).collect();
                    for i in icons {
                        self.named_icon(&i, 32.0);
                    }
                }
                // Sürüklerken parça değişirse sarma düşer: konum eski parçaya göre seçilmişti.
                let track = |m: &Option<pulse_core::event::Music>| m.as_ref().map(|m| (m.player.clone(), m.title.clone(), m.length_us));
                let before = track(&self.pulse.music);
                self.pulse.apply(e, now);
                if track(&self.pulse.music) != before {
                    self.scrub = None;
                }
                self.sync_art();
            }
            Msg::Control(c) => match c {
                Control::Reload => self.reload(),
                Control::Toggle => {
                    if self.pulse.is_open() {
                        self.close();
                    } else {
                        self.open(None);
                    }
                }
                Control::Open => self.open(None),
                Control::OpenPage(page) => self.open(Some(page)),
                Control::Close => self.close(),
                Control::PlayPause => self.send(Command::PlayPause),
                Control::Next => self.send(Command::Next),
                Control::Previous => self.send(Command::Previous),
                Control::TimerToggle => self.pulse.timer_toggle(now),
                Control::DismissPopup => self.pulse.dismiss_popup(),
            },
            Msg::Theme => crate::style::refresh_system_accent(),
            // Ekran yokken son hedef kalır; ekran gelince yeni kimliğiyle bildirilir.
            Msg::Outputs(all) => {
                self.carry_abort();
                if !all.is_empty() {
                    self.outputs = all;
                    self.query_areas();
                    self.place();
                }
            }
            Msg::Areas(all) => {
                self.areas = all.into_iter().collect();
                if self.carry.is_none() {
                    self.place();
                }
            }
        }
        self.after();
    }

    fn sync_art(&mut self) {
        let path = self.pulse.music.as_ref().and_then(|m| m.art.clone());
        if path == self.art_path {
            return;
        }
        self.art_path = path.clone();
        self.art = match (path, &self.cache) {
            (Some(p), Some(cache)) => {
                let limits = ImageLimits::new().with_max_source_pixels(ART_SOURCE_PIXELS);
                Some((
                    cache.file_scaled_with_limits(&p, 52.0, 2.0, limits),
                    cache.file_scaled_with_limits(&p, ART_BACKGROUND, 1.0, limits),
                ))
            }
            _ => None,
        };
    }

    fn reload(&mut self) {
        // Hava konumu (rorc) değişmiş olabilir: önbelleği bırak, sayfa açılınca yeniden çekilsin.
        if let Some(p) = pulse_sources::weather::cache_path() {
            let _ = std::fs::remove_file(p);
        }
        self.pulse.weather = None;
        self.pulse.weather_error = None;
        self.weather_asked = false;
        let config = Config::load();
        if !config.enabled {
            eprintln!("ro-pulse: Sistem Ayarları'ndan kapatıldı, çıkılıyor");
            pulse_sources::plasma_osd::release();
            std::process::exit(0);
        }
        let restart = config.modules != self.pulse.config.modules || config.game_apps != self.pulse.config.game_apps;
        self.pulse.set_config(config);
        self.carry_abort();
        self.place();
        if restart {
            // Modül kümesi değişti: kaynaklar yalnız açık modüller için başlatıldığından yeniden başla. Biraz
            // bekle: D-Bus'taki Reload çağrısı yanıtını ve PlacementChanged sinyalini göndermiş olsun.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                crate::restart();
            });
        }
    }

    // ---------- yer ----------

    /// Adanın ekranı: ayardaki takılıysa o, değilse birincil.
    pub fn output(&self) -> Option<&Output> {
        dock::pick(&self.outputs, &self.pulse.config.output)
    }

    /// Ekranın panellerden kalan alanı; bilinmiyorsa tamamı.
    pub fn area_of(&self, out: &Output) -> Rect {
        self.areas.get(&out.name).and_then(|a| a.intersect(&out.rect)).unwrap_or(out.rect)
    }

    pub fn area_of_output(&self) -> Option<Rect> {
        self.output().map(|o| self.area_of(o))
    }

    /// `w` genişliğindeki adanın yüzeydeki sol kenarı, ölçeksiz birimle.
    pub fn pad(&self, w: f32) -> f32 {
        let c = &self.pulse.config;
        let k = c.size.scale();
        Spot::of(c).pad(self.area_of_output().map(|a| a.w), crate::surface_size(c).0, w * k) / k
    }

    /// Yüzeyleri ayardaki yere koyar.
    pub fn place(&mut self) {
        let c = &self.pulse.config;
        let width = self.area_of_output().map(|a| a.w);
        let id = self.output().map(|o| o.id);
        let moved = id.is_some() && id != self.display;
        let target = id.filter(|_| moved).map(|id| rune::DisplayTarget::Native(rune::NativeDisplayId::Wayland(id)));
        if let Some(me) = &self.me {
            let size = crate::surface_size(c);
            let (edge, align, inset) = crate::anchor(c, width, size.0);
            me.set_edge(edge);
            me.set_align(align, inset);
            me.resize(size);
            if let Some(t) = &target {
                me.set_display(t.clone());
            }
        }
        if let Some(hot) = &self.hot {
            let (edge, align, inset) = crate::anchor(c, width, crate::style::HANDLE_SURFACE.0);
            hot.set_edge(edge);
            hot.set_align(align, inset);
            if let Some(t) = target {
                hot.set_display(t);
            }
            let place = HotPlace::new(c, width);
            hot.update_if(move |h, _| std::mem::replace(&mut h.place, place) != place);
        }
        if moved {
            self.display = id;
            self.surface_lost(Duration::from_millis(500));
        }
    }

    /// Sürüklenen görüntü için adanın o anki hali.
    pub fn face(&self) -> Ui {
        let mut ui = Ui::new(self.pulse.config.clone());
        ui.pulse = self.pulse.clone();
        ui.icons = self.icons.clone();
        ui.art = self.art.clone();
        ui
    }

    // ---------- kullanıcı ----------

    /// Basılıyken üstüne gelme zamanlayıcıları çalışmaz.
    pub fn hold_open(&mut self) {
        self.hover_open_at = None;
        self.hover_close_at = None;
        self.after();
    }

    pub fn open(&mut self, page: Option<Page>) {
        self.hover_open_at = None;
        self.hover_close_at = None;
        self.pulse.open(page);
        self.after();
    }

    pub fn close(&mut self) {
        self.hover_open_at = None;
        self.hover_close_at = None;
        if self.pulse.close() {
            self.closed_at = Some(Instant::now());
            self.weather_asked = false;
        }
        self.after();
    }

    /// Müzik çubuğu sürükleniyor ya da tıklandı (`frac`: çubuktaki yer, 0..1).
    pub fn scrub_to(&mut self, frac: f32) {
        self.scrub = Some(frac.clamp(0.0, 1.0));
        self.after();
    }

    /// Çubuk bırakıldı: konuma git. `cancelled` ise eski yerine döner.
    pub fn scrub_end(&mut self, cancelled: bool) {
        let Some(frac) = self.scrub.take() else { return };
        // İmleç sürüklerken adadan çıktıysa küçülme bekleyişi bırakınca baştan başlar.
        if self.hover_close_at.is_some() {
            self.hover_close_at = Some(Instant::now() + CLOSE_DELAY);
        }
        let len = self.pulse.music.as_ref().filter(|m| m.seekable()).map(|m| m.length_us);
        if let (false, Some(len)) = (cancelled, len) {
            let us = (f64::from(frac) * len as f64) as i64;
            self.send(Command::SetPosition(us));
            // Oynatıcının `Seeked` yanıtını beklemeden göster; yanıt gelince düzelir.
            self.pulse.apply(pulse_core::Event::MusicSeeked(us), Instant::now());
        }
        self.after();
    }

    pub fn press_island(&mut self) {
        if self.pulse.view() == View::Notification {
            self.pulse.dismiss_popup();
            self.open(Some(Page::Notifications));
        } else if !self.pulse.is_open() {
            self.open(None);
        }
    }

    pub fn hover(&mut self, over: bool) {
        let now = Instant::now();
        // Bırakılan ada imlecin altına gelir; hemen açılmasın, imleç yeniden gelince açılır.
        if self.carry.is_some() || (over && self.just_landed(now)) {
            return;
        }
        self.pulse.hold(over, now);
        if over {
            self.hover_close_at = None;
            let transient = self.pulse.view().is_transient();
            if self.pulse.config.expand == Expand::Hover && !self.pulse.is_open() && !transient {
                self.hover_open_at = Some(now + Duration::from_millis(140));
            }
        } else {
            self.hover_open_at = None;
            if self.pulse.is_open() && self.pulse.config.expand == Expand::Hover {
                self.hover_close_at = Some(now + CLOSE_DELAY);
            }
        }
        self.after();
    }

    fn just_landed(&self, now: Instant) -> bool {
        // Tutamağa küçülme (RETREAT) de bu sürenin içinde kalır.
        self.landed_at.is_some_and(|t| now.duration_since(t) < Duration::from_millis(900))
    }

    /// Ada tutamaç boyutunda mı çiziliyor (büyüme ya da küçülme anı).
    pub fn handle_shape(&self) -> bool {
        self.emerge_until.is_some() || self.retreat_until.is_some()
    }

    /// İmleç tutamağın üstüne geldi ya da ayrıldı.
    pub fn hot_hover(&mut self, over: bool) {
        let now = Instant::now();
        // İmleç üstündeyken tutamaç kalkmaz; ayrılınca süre baştan.
        self.hot_over = over;
        if self.hot_shown {
            self.hot_until = (!over).then(|| now + self.handle_linger());
        }
        let just_closed = self.closed_at.is_some_and(|t| now.duration_since(t) < Duration::from_millis(900)) || self.just_landed(now);
        self.hot_open_at = (over && !just_closed && self.pulse.hot_zone()).then(|| now + HOT_DWELL);
        self.after();
    }

    /// Tutamağa tıklandı: hemen aç.
    pub fn hot_press(&mut self) {
        self.hot_open_at = Some(Instant::now());
        self.tick();
    }

    /// Ekran takıldı, çıkarıldı ya da bir an yok oldu (konsol geçişi, uyku); ya da KWin yüzeyi kapattı. Yüzey
    /// ekranla birlikte sessizce kalkar, `shown` ise doğru kalır; ada bu yüzden bir daha açılmazdı. Kapanma
    /// bildirimi ekran olayından sonra gelebildiği için biraz bekleyip açarız.
    pub fn surface_lost(&mut self, wait: Duration) {
        self.reshow_at = Some(Instant::now() + wait);
        self.after();
    }

    fn reshow(&mut self) {
        // Zaten açık yüzeyde show() bir şey yapmaz.
        if let Some(me) = self.me.as_ref().filter(|_| self.shown) {
            me.show();
        }
        if let Some(hot) = self.hot.as_ref().filter(|_| self.hot_shown) {
            hot.show();
        }
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        self.pulse.tick(now);
        self.carry_tick(now);
        if self.reshow_at.is_some_and(|t| t <= now) {
            self.reshow_at = None;
            self.reshow();
        }
        if self.emerge_until.is_some_and(|t| t <= now) {
            self.emerge_until = None;
        }
        if self.retreat_until.is_some_and(|t| t <= now) {
            self.retreat_until = None;
            if !self.pulse.visible() && self.carry.is_none() {
                if let Some(me) = &self.me {
                    me.hide();
                }
                self.shown = false;
            }
        }
        if self.hot_open_at.is_some_and(|t| t <= now) {
            self.hot_open_at = None;
            self.open(None);
            // İmleç kenarda kaldı, adaya inmedi: kısa süre sonra kapan.
            self.hover_close_at = Some(now + CLOSE_DELAY);
            self.after();
            return;
        }
        if self.hover_open_at.is_some_and(|t| t <= now) {
            self.hover_open_at = None;
            self.open(None);
            return;
        }
        if self.scrub.is_none() && self.hover_close_at.is_some_and(|t| t <= now) {
            self.hover_close_at = None;
            self.close();
            return;
        }
        if self.taken.as_ref().is_some_and(|(_, t)| *t <= now) {
            self.taken = None;
        }
        self.after();
    }


    pub fn take_clip(&mut self, text: String) {
        self.send(Command::SetClipboard(text.clone()));
        self.taken = Some((text, Instant::now() + Duration::from_millis(1100)));
        self.after();
    }

    pub fn music_cmd(&mut self, cmd: Command) {
        self.send(cmd);
        self.pulse.touch(Instant::now());
        self.after();
    }

    fn handle_linger(&self) -> Duration {
        Duration::from_secs(u64::from(self.pulse.config.handle_secs))
    }

    /// Açık adanın (görünmez payıyla) yeni yeri.
    pub fn set_area(&mut self, rect: [f32; 4]) {
        let k = self.pulse.config.size.scale();
        self.area = Some(rect.map(|v| v * k));
        self.sync_outside();
    }

    /// Ada açıkken dışarı tıklama yakalayıcısı: yalnız ada ve görünmez payı dışında kalan tıklamalar kapatır.
    fn sync_outside(&mut self) {
        let want = if self.pulse.is_open() { self.area } else { None };
        if want == self.outside {
            return;
        }
        self.outside = want;
        if let Some(me) = &self.me {
            me.set_outside(want.map(|r| rune::OutsideArea { holes: vec![r], bands: [0.0; 4] }));
        }
    }

    /// Her değişiklikten sonra: görünürlük, istekler, bir sonraki uyanma.
    pub fn after(&mut self) {
        let now = Instant::now();
        self.carry_check();
        let carried = self.carry.is_some();
        let visible = self.pulse.visible() || carried;
        let animate = self.pulse.config.animation != Animation::Off;
        if let Some(me) = &self.me {
            if visible {
                self.retreat_until = None;
                if !self.shown {
                    // Görünür oluyor: önce tutamaç boyutunda, sonra yaylanarak asıl boyuta.
                    me.show();
                    self.shown = true;
                    if animate {
                        self.emerge_until = Some(now + EMERGE);
                    }
                }
            } else if self.shown {
                if animate {
                    // Gizleniyor: önce tutamağa küçül, yüzey sonra kalkar (tick).
                    if self.retreat_until.is_none() {
                        self.retreat_until = Some(now + RETREAT);
                        self.emerge_until = None;
                    }
                } else {
                    me.hide();
                    self.shown = false;
                }
            }
        }
        // Tutamaç (ekranı kaplayan pencerede gizli adanın yerindeki çizgi) ayardaki süre kadar kalır, sonra
        // tamamen kalkar. Ada yeniden görünene (yeni olay) ya da pencere ekranı bırakana kadar gelmez.
        let wanted = self.pulse.hot_zone() && !self.shown;
        if !wanted {
            self.hot_spent = false;
            self.hot_until = None;
        } else if !self.hot_spent && !self.hot_shown {
            self.hot_until = Some(now + self.handle_linger());
        }
        if wanted && !self.hot_over && self.hot_until.is_some_and(|t| t <= now) {
            self.hot_spent = true;
            self.hot_until = None;
        }
        let hot = wanted && !self.hot_spent;
        if let Some(h) = &self.hot {
            if hot != self.hot_shown {
                if hot { h.show() } else { h.hide() }
                self.hot_shown = hot;
            }
        }
        if !hot {
            self.hot_open_at = None;
            // Yüzey kalkınca "ayrıldı" bildirimi gelmez.
            self.hot_over = false;
        }
        if self.pulse.view() == View::Open(Page::Weather) && !self.weather_asked {
            self.weather_asked = true;
            self.send(Command::FetchWeather);
        }
        let mut next = self.pulse.next_deadline(now);
        let mut add = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        add(self.hover_open_at);
        add(self.hover_close_at.filter(|_| self.scrub.is_none()));
        add(self.hot_open_at);
        add(self.hot_until);
        add(self.emerge_until);
        add(self.retreat_until);
        add(self.reshow_at);
        add(self.carry_deadline(now));
        add(self.taken.as_ref().map(|(_, t)| *t));
        // Açık müzik sayfasında ilerleme çubuğu saniyede bir.
        if visible && self.pulse.view() == View::Open(Page::Music) && self.pulse.playing() {
            add(Some(now + Duration::from_secs(1)));
        }
        if let Some(s) = &self.sched {
            s.set(next);
        }
        self.sync_outside();
        // Kilit ekranı ve diğer dinleyiciler için (docs/STATE.md); yalnız gerçek değişiklik yayımlanır.
        pulse_sources::state::publish(self.pulse.snapshot(now));
    }
}

#[cfg(test)]
mod tests {
    use super::usable_icon_name;

    #[test]
    fn icon_names_that_crash_rune_are_dropped() {
        assert!(!usable_icon_name("ğabc"));
        assert!(!usable_icon_name(""));
        assert!(!usable_icon_name(&"a".repeat(5000)));
        assert!(usable_icon_name("org.kde.dolphin"));
        assert!(usable_icon_name("/usr/share/icons/Çizim.png"));
    }
}
