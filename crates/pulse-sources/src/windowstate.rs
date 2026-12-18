// SPDX-License-Identifier: GPL-3.0-or-later
//! Pencere durumu: Plasma'nın pencere yönetimi protokolü (`org_kde_plasma_window_management`).
//!
//! KDE'nin görev yöneticisi kitaplığı da bu protokolü kullanır. KWin protokolü yalnız izinli istemcilere
//! açar: `.desktop` dosyasında `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management`. Protokol yoksa
//! (başka bir kompozitör ya da izin yok) bu kaynak kapanır; yedek yol KWin betiğidir
//! (`kwin/`, `org.ro.Pulse.SetCovered`).
//!
//! "Ekranı kaplıyor" = etkin pencere büyütülmüş ya da tam ekran ve küçültülmemiş.

use std::collections::HashMap;

use pulse_core::Event;
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_plasma::plasma_window_management::client::{org_kde_plasma_window, org_kde_plasma_window_management};

use crate::{Msg, Sink};

const ACTIVE: u32 = 1 << 0;
const MINIMIZED: u32 = 1 << 1;
const MAXIMIZED: u32 = 1 << 2;
const FULLSCREEN: u32 = 1 << 3;

struct App {
    sink: Sink,
    manager: Option<org_kde_plasma_window_management::OrgKdePlasmaWindowManagement>,
    states: HashMap<u32, u32>,
    covered: Option<bool>,
}

impl App {
    fn update(&mut self) {
        let covered = self
            .states
            .values()
            .any(|s| s & ACTIVE != 0 && s & MINIMIZED == 0 && s & (MAXIMIZED | FULLSCREEN) != 0);
        if self.covered != Some(covered) {
            self.covered = Some(covered);
            (self.sink)(Msg::Event(Event::Covered(covered)));
        }
    }
}

pub fn run(sink: Sink) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut app = App { sink, manager: None, states: HashMap::new(), covered: None };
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
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == org_kde_plasma_window_management::OrgKdePlasmaWindowManagement::interface().name {
                let v = version.min(16);
                app.manager = Some(registry.bind(name, v, qh, ()));
            }
        }
    }
}

impl Dispatch<org_kde_plasma_window_management::OrgKdePlasmaWindowManagement, ()> for App {
    fn event(
        _: &mut Self,
        manager: &org_kde_plasma_window_management::OrgKdePlasmaWindowManagement,
        event: org_kde_plasma_window_management::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use org_kde_plasma_window_management::Event as E;
        match event {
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
                app.states.insert(*id, flags);
                app.update();
            }
            E::Unmapped => {
                app.states.remove(id);
                window.destroy();
                app.update();
            }
            _ => {}
        }
    }
}
