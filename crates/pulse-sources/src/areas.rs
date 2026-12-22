// SPDX-License-Identifier: GPL-3.0-or-later
//! Panellerin dışında kalan alan.
//!
//! KWin adayı panellerin dışına yerleştirir ama Wayland istemcisi yüzeyinin nereye konduğunu bilemez; sürüklerken
//! imlecin masaüstündeki yeri bu alandan hesaplanır. Panellerin hangi yanda olduğunu plasmashell'in
//! `StrutManager` arayüzü söyler, ama yüzen panelin çevresindeki boşluğu da panelden sayar. Alanın gerçek
//! boyutunu KWin'den öğreniriz (bkz. [`sizes`]). plasmashell yoksa ekranın tamamı sayılır.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use pulse_core::{Output, Rect};
use wayland_client::protocol::{wl_compositor, wl_output, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::{Msg, Sink};

const SHELL: &str = "org.kde.plasmashell";
/// KWin'in yanıtı için en uzun bekleyiş; genelde birkaç milisaniye sürer.
const WAIT: Duration = Duration::from_millis(150);

pub async fn query(conn: zbus::Connection, sink: Sink, outputs: Vec<Output>) {
    // Çağrı plasmashell'i başlatmasın.
    let Ok(dbus) = zbus::fdo::DBusProxy::new(&conn).await else { return };
    if !dbus.name_has_owner(zbus::names::BusName::from_static_str(SHELL).expect("geçerli ad")).await.unwrap_or(false) {
        return;
    }
    let mut areas = Vec::new();
    for out in outputs {
        let reply = conn
            .call_method(Some(SHELL), "/StrutManager", Some("org.kde.PlasmaShell.StrutManager"), "availableScreenRect", &(out.name.as_str(),))
            .await;
        if let Ok((x, y, w, h)) = reply.and_then(|r| r.body().deserialize::<(i32, i32, i32, i32)>()) {
            if w > 0 && h > 0 {
                areas.push((out, Rect::new(x as f32, y as f32, w as f32, h as f32)));
            }
        }
    }
    let sizes = blocking::unblock(sizes).await;
    let areas = areas
        .into_iter()
        .map(|(out, area)| {
            let area = sizes.get(&out.name).map_or(area, |size| fit(out.rect, area, *size));
            (out.name, area)
        })
        .collect();
    sink(Msg::Areas(areas));
}

/// plasmashell'in verdiği `area`'yı KWin'in verdiği boyuta getirir: fark panelin olduğu yandandır, iki yanda da
/// panel varsa ikiye bölünür.
fn fit(screen: Rect, area: Rect, (w, h): (f32, f32)) -> Rect {
    let axis = |s0: f32, s: f32, a0: f32, a: f32, real: f32| {
        let (before, after) = (a0 - s0, s0 + s - a0 - a);
        let share = match (before > 0.0, after > 0.0) {
            (true, true) => 0.5,
            (true, false) => 1.0,
            _ => 0.0,
        };
        ((a0 - (real - a) * share).max(s0), real)
    };
    let (x, w) = axis(screen.x, screen.w, area.x, area.w, w);
    let (y, h) = axis(screen.y, screen.h, area.y, area.h, h);
    Rect::new(x, y, w, h)
}

/// KWin'in panellerin dışında bıraktığı alanın boyutu, bağlayıcı adıyla. Her ekranda dört kenara yaslı, hiç
/// çizilmeyen (içeriği olmayan) bir katman yüzeyi açılır; KWin ona alanın boyutunu önerir.
fn sizes() -> HashMap<String, (f32, f32)> {
    let mut probe = Probe::default();
    let Ok(conn) = Connection::connect_to_env() else { return HashMap::new() };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    // Önce genel nesneler, sonra ekran adları.
    if queue.roundtrip(&mut probe).is_err() || queue.roundtrip(&mut probe).is_err() {
        return HashMap::new();
    }
    let (Some(compositor), Some(shell)) = (&probe.compositor, &probe.shell) else { return HashMap::new() };
    let mut surfaces = Vec::new();
    for (i, (output, _)) in probe.outputs.iter().enumerate() {
        let surface = compositor.create_surface(&qh, ());
        let layer = shell.get_layer_surface(&surface, Some(output), zwlr_layer_shell_v1::Layer::Background, "ro-pulse-area".into(), &qh, i);
        layer.set_anchor(zwlr_layer_surface_v1::Anchor::all());
        surface.commit();
        surfaces.push((layer, surface));
    }
    let start = Instant::now();
    while probe.sizes.len() < surfaces.len() && start.elapsed() < WAIT {
        if queue.roundtrip(&mut probe).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    for (layer, surface) in surfaces {
        layer.destroy();
        surface.destroy();
    }
    let _ = queue.roundtrip(&mut probe);
    probe.sizes.into_iter().map(|(i, size)| (std::mem::take(&mut probe.outputs[i].1), size)).collect()
}

#[derive(Default)]
struct Probe {
    compositor: Option<wl_compositor::WlCompositor>,
    shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    outputs: Vec<(wl_output::WlOutput, String)>,
    /// `outputs` sırası → boyut.
    sizes: HashMap<usize, (f32, f32)>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Probe {
    fn event(p: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let wl_registry::Event::Global { name, interface, version } = event else { return };
        match interface.as_str() {
            "wl_compositor" => p.compositor = Some(registry.bind(name, 1, qh, ())),
            "zwlr_layer_shell_v1" => p.shell = Some(registry.bind(name, 1, qh, ())),
            // Bağlayıcı adı 4. sürümde geldi.
            "wl_output" if version >= 4 => {
                let i = p.outputs.len();
                p.outputs.push((registry.bind(name, 4, qh, i), String::new()));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, usize> for Probe {
    fn event(p: &mut Self, _: &wl_output::WlOutput, event: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            p.outputs[*i].1 = name;
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, usize> for Probe {
    fn event(
        p: &mut Self,
        _: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        i: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { width, height, .. } if width > 0 && height > 0 => {
                p.sizes.insert(*i, (width as f32, height as f32));
            }
            _ => {}
        }
    }
}

delegate_noop!(Probe: ignore wl_compositor::WlCompositor);
delegate_noop!(Probe: ignore wl_surface::WlSurface);
delegate_noop!(Probe: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { x: 1920.0, y: 0.0, w: 1920.0, h: 976.0 };

    #[test]
    fn yuzen_panelin_boslugu_adaya_kalir() {
        // Alt: 72 yerine 56.
        assert_eq!(fit(SCREEN, Rect::new(1920.0, 0.0, 1920.0, 904.0), (1920.0, 920.0)), Rect::new(1920.0, 0.0, 1920.0, 920.0));
        // Üst ve sol: köşe de kayar.
        assert_eq!(fit(SCREEN, Rect::new(1920.0, 72.0, 1920.0, 904.0), (1920.0, 920.0)), Rect::new(1920.0, 56.0, 1920.0, 920.0));
        assert_eq!(fit(SCREEN, Rect::new(1992.0, 0.0, 1848.0, 976.0), (1864.0, 976.0)), Rect::new(1976.0, 0.0, 1864.0, 976.0));
        // İki yanda da panel.
        assert_eq!(fit(SCREEN, Rect::new(1920.0, 72.0, 1920.0, 832.0), (1920.0, 864.0)), Rect::new(1920.0, 56.0, 1920.0, 864.0));
        // Panel yok, boyut aynı.
        assert_eq!(fit(SCREEN, SCREEN, (1920.0, 976.0)), SCREEN);
    }
}
