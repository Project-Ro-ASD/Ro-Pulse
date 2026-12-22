// SPDX-License-Identifier: GPL-3.0-or-later
//! Pano: Klipper (`org.kde.klipper /klipper`, arayüz `org.kde.klipper.klipper`).
//!
//! Wayland'de odak almayan bir yüzey panoyu kendisi okuyamaz; Klipper zaten geçmişi tutuyor. Pulse ikinci bir
//! kopya saklamaz. Parola yöneticilerinin "gizli" işaretlediği öğeleri Klipper geçmişe almaz.

use futures_lite::StreamExt;
use pulse_core::Event;
use zbus::Proxy;

use crate::{Command, Msg, Sink, log};

pub async fn run(conn: zbus::Connection, sink: Sink, commands: async_channel::Receiver<Command>) {
    if let Err(e) = crate::wait_for_name(&conn, "org.kde.klipper").await {
        log("pano", e);
        return;
    }
    let klipper = match Proxy::new(&conn, "org.kde.klipper", "/klipper", "org.kde.klipper.klipper").await {
        Ok(p) => p,
        Err(e) => {
            log("pano", e);
            return;
        }
    };
    let read = |p: &Proxy<'static>| {
        let p = p.clone();
        let sink = sink.clone();
        async move {
            match p.call::<_, _, Vec<String>>("getClipboardHistoryMenu", &()).await {
                Ok(items) => sink(Msg::Event(Event::ClipboardHistory(items))),
                Err(e) => log("pano", format!("Klipper okunamadı: {e}")),
            }
        }
    };
    read(&klipper).await;

    // Sinyaller okuma sürerken de boşaltılır (bkz. `crate::pump`); biriken güncellemeler tek okumaya iner.
    let (tx, rx) = async_channel::bounded::<()>(1);
    let signals = async {
        let Ok(mut s) = klipper.receive_signal("clipboardHistoryUpdated").await else { return };
        while s.next().await.is_some() {
            let _ = tx.try_send(());
        }
        tx.close();
    };
    let reads = async {
        while rx.recv().await.is_ok() {
            read(&klipper).await;
        }
    };
    let updates = futures_lite::future::zip(signals, reads);
    let cmds = async {
        while let Ok(cmd) = commands.recv().await {
            let r = match cmd {
                Command::SetClipboard(t) => klipper.call_method("setClipboardContents", &(t.as_str(),)).await.map(|_| ()),
                Command::ClearClipboard => klipper.call_method("clearClipboardHistory", &()).await.map(|_| ()),
                _ => Ok(()),
            };
            if let Err(e) = r {
                log("pano", e);
            }
        }
    };
    futures_lite::future::zip(updates, cmds).await;
}
