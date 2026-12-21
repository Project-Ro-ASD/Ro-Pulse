// SPDX-License-Identifier: GPL-3.0-or-later
//! Pencere durumu: Plasma'nın pencere yönetimi protokolü (`org_kde_plasma_window_management`).
//!
//! KDE'nin görev yöneticisi kitaplığı da bu protokolü kullanır. KWin protokolü yalnız izinli istemcilere
//! açar: `.desktop` dosyasında `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management`. Protokol yoksa
//! (başka bir kompozitör ya da izin yok) bu kaynak kapanır; yedek yol KWin betiğidir
//! (`kwin/`, `org.ro.Pulse.SetCovered`).
//!
//! Durum (kararlar 2026-12-18/19, VM testi): büyütülmüş pencerede yalnız boştaki ada çekilir (pencere
//! başlığıyla çakışmasın); tam ekranda ada gizlenir; tam ekrandaki pencere oyunsa hiç gelmez (bkz. [`is_game`]).
//! Odak panelde ya da açılır pencerede kalırsa son etkin normal pencere sayılır.

use std::collections::HashMap;

use pulse_core::{Event, Output, Rect, Screen};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_plasma::output_order::v1::client::kde_output_order_v1;
use wayland_protocols_plasma::plasma_window_management::client::{org_kde_plasma_window, org_kde_plasma_window_management};

use crate::{Msg, Sink};

const ACTIVE: u32 = 1 << 0;
const MINIMIZED: u32 = 1 << 1;
const MAXIMIZED: u32 = 1 << 2;
const FULLSCREEN: u32 = 1 << 3;
/// Görev çubuğunda görünmeyen yüzeyler: Plasma'nın masaüstü, paneller, açılır pencereler.
const SKIP_TASKBAR: u32 = 0x1000;

#[derive(Default)]
struct Window {
    flags: u32,
    app_id: String,
    pid: Option<u32>,
}

struct Monitor {
    output: wl_output::WlOutput,
    xdg: Option<zxdg_output_v1::ZxdgOutputV1>,
    /// Bağlayıcı adı.
    name: String,
    /// Masaüstündeki yeri, mantıksal piksel.
    rect: Rect,
}

struct App {
    sink: Sink,
    game_apps: Vec<String>,
    manager: Option<org_kde_plasma_window_management::OrgKdePlasmaWindowManagement>,
    windows: HashMap<u32, Window>,
    screen: Option<Screen>,
    app: Option<String>,
    /// "Masaüstünü göster" kipi: pencereler gizli, ada normal davranır.
    showing_desktop: bool,
    /// Son etkin normal pencere. Odak bir panelde, açılır pencerede (Kontrol Merkezi) ya da hiçbir yerde
    /// değilse ekranın durumu ona göre: açılır pencere kapanınca KWin odağı her zaman geri vermiyor.
    last: Option<u32>,
    /// Ekranlar: genel ad (bütün istemcilerde aynı) → ekran.
    monitors: HashMap<u32, Monitor>,
    xdg_outputs: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    /// KWin'in ekran sırası; ilki birincil. `incoming`: `done` gelene kadar toplanan liste.
    order: Vec<String>,
    incoming: Vec<String>,
    outputs: Vec<Output>,
}

impl App {
    /// Ekranlar değiştiyse bildirir. Ekran verilmezse yüzeyin yerini KWin seçer ve ada her gizlenip
    /// göründüğünde o an etkin ekrana atlar.
    fn update_outputs(&mut self) {
        // Yeni ekranın bilgisi henüz tamamlanmadı: `done` gelince yeniden bakılır.
        if self.monitors.values().any(|m| m.name.is_empty() || m.rect.w <= 0.0) {
            return;
        }
        let mut all: Vec<Output> =
            self.monitors.iter().map(|(id, m)| Output { id: *id, name: m.name.clone(), rect: m.rect }).collect();
        all.retain(|o| self.order.contains(&o.name));
        all.sort_by_key(|o| self.order.iter().position(|n| *n == o.name));
        if self.outputs != all {
            self.outputs.clone_from(&all);
            (self.sink)(Msg::Outputs(all));
        }
    }

    fn describe(&mut self, id: u32, qh: &QueueHandle<Self>) {
        if let (Some(manager), Some(m)) = (&self.xdg_outputs, self.monitors.get_mut(&id)) {
            if m.xdg.is_none() {
                m.xdg = Some(manager.get_xdg_output(&m.output, qh, id));
            }
        }
    }

    fn update(&mut self) {
        let normal = |w: &Window| w.flags & MINIMIZED == 0 && w.flags & SKIP_TASKBAR == 0;
        let active = if self.showing_desktop {
            None
        } else if let Some((id, _)) = self.windows.iter().find(|(_, w)| w.flags & ACTIVE != 0 && normal(w)) {
            self.last = Some(*id);
            self.windows.get(id)
        } else {
            self.last.and_then(|id| self.windows.get(&id)).filter(|w| normal(w))
        };
        let screen = match active {
            Some(w) if w.flags & FULLSCREEN != 0 && is_game(&w.app_id, w.pid, &self.game_apps) => Screen::Game,
            Some(w) if w.flags & FULLSCREEN != 0 => Screen::Fullscreen,
            Some(w) if w.flags & MAXIMIZED != 0 => Screen::Maximized,
            _ => Screen::Normal,
        };
        // Uygulama kimliği önce: çekirdek tam ekranın tarayıcı olup olmadığına buna bakar.
        let app = active.map(|w| w.app_id.clone()).unwrap_or_default();
        if self.app.as_ref() != Some(&app) {
            self.app = Some(app.clone());
            (self.sink)(Msg::Event(Event::ActiveApp(app)));
        }
        if self.screen != Some(screen) {
            self.screen = Some(screen);
            (self.sink)(Msg::Event(Event::Screen(screen)));
        }
    }
}

/// Tam ekrandaki pencere oyun mu.
///
/// - Kullanıcının listesi (`ro-pulserc` → `GameApps`),
/// - Steam (`steam_app_*` kimliği, süreç ortamında sıfırdan farklı `SteamAppId` / `SteamGameId`),
/// - gamescope, Wine / Proton (`*.exe` kimliği, `wine`/`proton` ikilisi), Lutris ve Heroic oyunları.
pub fn is_game(app_id: &str, pid: Option<u32>, extra: &[String]) -> bool {
    let id = app_id.to_ascii_lowercase();
    if extra.iter().any(|g| g.eq_ignore_ascii_case(app_id)) {
        return true;
    }
    if id.starts_with("steam_app_") || id.contains("gamescope") || id.ends_with(".exe") {
        return true;
    }
    let Some(pid) = pid else { return false };
    if let Ok(env) = std::fs::read(format!("/proc/{pid}/environ")) {
        for var in env.split(|b| *b == 0) {
            let var = String::from_utf8_lossy(var);
            if let Some((k, v)) = var.split_once('=') {
                let game_var = matches!(k, "SteamAppId" | "SteamGameId" | "LUTRIS_GAME_UUID" | "HEROIC_APP_NAME");
                if game_var && !v.is_empty() && v != "0" {
                    return true;
                }
            }
        }
    }
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let name = exe.rsplit('/').next().unwrap_or("");
    name.starts_with("wine") || name.contains("proton") || name.contains("gamescope")
}

pub fn run(sink: Sink, game_apps: Vec<String>) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut app = App { sink, game_apps, manager: None, windows: HashMap::new(), screen: None, app: None, showing_desktop: false, last: None, monitors: HashMap::new(), xdg_outputs: None, order: Vec::new(), incoming: Vec::new(), outputs: Vec::new() };
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    if app.manager.is_none() {
        return Err("org_kde_plasma_window_management yok".into());
    }
    loop {
        queue.blocking_dispatch(&mut app).map_err(|e| e.to_string())?;
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(app: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } => {
                if interface == org_kde_plasma_window_management::OrgKdePlasmaWindowManagement::interface().name {
                    let v = version.min(16);
                    app.manager = Some(registry.bind(name, v, qh, ()));
                } else if interface == wl_output::WlOutput::interface().name && version >= 4 {
                    // Bağlayıcı adı 4. sürümde geldi.
                    let output = registry.bind(name, 4, qh, name);
                    app.monitors.insert(name, Monitor { output, xdg: None, name: String::new(), rect: Rect::default() });
                    app.describe(name, qh);
                } else if interface == zxdg_output_manager_v1::ZxdgOutputManagerV1::interface().name {
                    app.xdg_outputs = Some(registry.bind(name, version.min(3), qh, ()));
                    let ids: Vec<u32> = app.monitors.keys().copied().collect();
                    for id in ids {
                        app.describe(id, qh);
                    }
                } else if interface == kde_output_order_v1::KdeOutputOrderV1::interface().name {
                    registry.bind::<kde_output_order_v1::KdeOutputOrderV1, _, _>(name, 1, qh, ());
                }
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(m) = app.monitors.remove(&name) {
                    if let Some(xdg) = m.xdg {
                        xdg.destroy();
                    }
                    m.output.release();
                    app.update_outputs();
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for App {
    fn event(app: &mut Self, _: &wl_output::WlOutput, event: wl_output::Event, id: &u32, _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_output::Event::Name { name } => {
                if let Some(m) = app.monitors.get_mut(id) {
                    m.name = name;
                }
            }
            wl_output::Event::Done => app.update_outputs(),
            _ => {}
        }
    }
}

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
        _: zxdg_output_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, u32> for App {
    fn event(app: &mut Self, _: &zxdg_output_v1::ZxdgOutputV1, event: zxdg_output_v1::Event, id: &u32, _: &Connection, _: &QueueHandle<Self>) {
        let Some(m) = app.monitors.get_mut(id) else { return };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => (m.rect.x, m.rect.y) = (x as f32, y as f32),
            zxdg_output_v1::Event::LogicalSize { width, height } => (m.rect.w, m.rect.h) = (width as f32, height as f32),
            // 3. sürümden önce bilgi `wl_output.done` ile değil bununla biter.
            zxdg_output_v1::Event::Done => app.update_outputs(),
            _ => {}
        }
    }
}

impl Dispatch<kde_output_order_v1::KdeOutputOrderV1, ()> for App {
    fn event(app: &mut Self, _: &kde_output_order_v1::KdeOutputOrderV1, event: kde_output_order_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            kde_output_order_v1::Event::Output { output_name } => app.incoming.push(output_name),
            kde_output_order_v1::Event::Done => {
                app.order = std::mem::take(&mut app.incoming);
                app.update_outputs();
            }
            _ => {}
        }
    }
}

impl Dispatch<org_kde_plasma_window_management::OrgKdePlasmaWindowManagement, ()> for App {
    fn event(
        app: &mut Self,
        manager: &org_kde_plasma_window_management::OrgKdePlasmaWindowManagement,
        event: org_kde_plasma_window_management::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use org_kde_plasma_window_management::Event as E;
        match event {
            E::ShowDesktopChanged { state } => {
                app.showing_desktop = state != 0;
                app.update();
            }
            E::WindowWithUuid { id, uuid } => {
                manager.get_window_by_uuid(uuid, qh, id);
            }
            #[allow(deprecated)]
            E::Window { id } => {
                // Eski sürümler: uuid olmadan.
                if manager.version() < 13 {
                    manager.get_window(id, qh, id);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<org_kde_plasma_window::OrgKdePlasmaWindow, u32> for App {
    fn event(
        app: &mut Self,
        window: &org_kde_plasma_window::OrgKdePlasmaWindow,
        event: org_kde_plasma_window::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use org_kde_plasma_window::Event as E;
        match event {
            E::StateChanged { flags } => {
                app.windows.entry(*id).or_default().flags = flags;
                app.update();
            }
            E::AppIdChanged { app_id } => {
                app.windows.entry(*id).or_default().app_id = app_id;
                app.update();
            }
            E::PidChanged { pid } => {
                app.windows.entry(*id).or_default().pid = Some(pid);
                app.update();
            }
            E::Unmapped => {
                app.windows.remove(id);
                window.destroy();
                app.update();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_game;

    #[test]
    fn oyun_kimlikleri() {
        assert!(is_game("steam_app_570", None, &[]));
        assert!(is_game("eldenring.exe", None, &[]));
        assert!(is_game("gamescope", None, &[]));
        assert!(is_game("org.kde.kpat", None, &["org.kde.kpat".into()]));
        assert!(!is_game("firefox", None, &[]));
        assert!(!is_game("org.mozilla.firefox", Some(std::process::id()), &[]), "test sürecinin ortamı oyun değil");
    }
}
