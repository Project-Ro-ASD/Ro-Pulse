// SPDX-License-Identifier: GPL-3.0-or-later
//! Arayüzden D-Bus servisine durum aktarımı.
//!
//! Arayüz her değişiklikten sonra [`publish`] çağırır. Yalnız zamanın akışından öte bir şey değiştiyse
//! saklanır ve `org.ro.Pulse` servisi uyandırılır (`docs/STATE.md`).

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use pulse_core::Snapshot;

struct Hub {
    latest: Mutex<Option<(Snapshot, Instant)>>,
    tx: async_channel::Sender<()>,
    rx: async_channel::Receiver<()>,
}

fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    HUB.get_or_init(|| {
        // Tek yuva: uyandırma birikmez, servis her uyanışta en son durumu okur.
        let (tx, rx) = async_channel::bounded(1);
        Hub { latest: Mutex::new(None), tx, rx }
    })
}

/// Arayüzün son durumu. Öncekinden zamanın akışı dışında farkı yoksa bir şey yapmaz.
pub fn publish(snapshot: Snapshot) {
    let now = Instant::now();
    let h = hub();
    {
        let mut latest = h.latest.lock().unwrap();
        if let Some((old, at)) = &*latest {
            if !old.changed(&snapshot, now.saturating_duration_since(*at)) {
                return;
            }
        }
        *latest = Some((snapshot, now));
    }
    wake();
}

/// Servisi uyandırır (ör. kilit durumu değişti).
pub(crate) fn wake() {
    let _ = hub().tx.try_send(());
}

/// Son durum ve alındığı an.
pub(crate) fn latest() -> Option<(Snapshot, Instant)> {
    hub().latest.lock().unwrap().clone()
}

/// Son durum, şimdiye ilerletilmiş.
pub(crate) fn current() -> Snapshot {
    latest().map(|(s, at)| s.advanced(at.elapsed())).unwrap_or_default()
}

pub(crate) fn changes() -> async_channel::Receiver<()> {
    hub().rx.clone()
}
