// SPDX-License-Identifier: GPL-3.0-or-later
//! Ro Pulse veri kaynakları.
//!
//! Her kaynak KDE'nin ya da freedesktop'un kendi arayüzünü dinler ve çekirdeğe [`pulse_core::Event`]
//! gönderir. Yoklama yok: hepsi sinyalle çalışır. Kapalı modülün kaynağı hiç başlatılmaz.
//!
//! Tüm D-Bus kaynakları tek bir iş parçacığında, tek bir async yürütücüde çalışır. Pencere durumu Wayland
//! olay kuyruğu için kendi iş parçacığını kullanır.

use std::sync::Arc;

use pulse_core::{Config, Event};

mod bluetooth;
mod clipboard;
mod control;
mod mpris;
mod notifications;
mod osd;
pub mod plasma_osd;
pub mod state;
mod theme;
pub mod weather;
mod windowstate;

/// Arayüze giden ileti.
#[derive(Debug)]
pub enum Msg {
    Event(Event),
    Control(Control),
    /// Sistemin vurgu rengi ya da renk şeması değişti.
    Theme,
    /// Birincil ekran (Wayland `wl_output` genel adı) belli oldu ya da değişti; `None`: ekran yok.
    Output(Option<u32>),
}

/// `org.ro.Pulse` D-Bus servisinden gelen istekler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Ayarlar değişti, `ro-pulserc` yeniden okunmalı.
    Reload,
    Toggle,
    Open,
    /// Belirli bir sayfayla aç (kısayollar ve deneme için).
    OpenPage(pulse_core::Page),
    Close,
    /// Kilit ekranından (docs/STATE.md).
    PlayPause,
    Next,
    Previous,
    TimerToggle,
    DismissPopup,
}

/// Arayüzden kaynaklara giden komutlar.
#[derive(Clone, Debug)]
pub enum Command {
    PlayPause,
    Next,
    Previous,
    /// Çalan parçada mutlak konuma git (mikrosaniye).
    SetPosition(i64),
    /// Bildirim eylemi (id, anahtar).
    InvokeAction(u32, String),
    /// Bildirimi Plasma'da da kapat.
    CloseNotification(u32),
    /// Plasma'nın "Rahatsız etme" durumu.
    SetDoNotDisturb(bool),
    SetClipboard(String),
    ClearClipboard,
    /// Hava verisi iste (önbellek tazeyse önbellekten).
    FetchWeather,
}

pub type Sink = Arc<dyn Fn(Msg) + Send + Sync>;

/// Kaynaklara komut göndermek için tutamak.
#[derive(Clone)]
pub struct Sources {
    tx: async_channel::Sender<Command>,
}

impl Sources {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.try_send(cmd);
    }

    /// Gerçek kaynaklar olmadan bir tutamak ve komutların düştüğü alıcı (deneme kipi için).
    pub fn detached() -> (Sources, async_channel::Receiver<Command>) {
        let (tx, rx) = async_channel::unbounded();
        (Sources { tx }, rx)
    }
}

pub(crate) fn log(source: &str, msg: impl std::fmt::Display) {
    eprintln!("ro-pulse [{source}]: {msg}");
}

/// Bir D-Bus adının sahibi olana kadar bekler. Pulse oturumda Plasma'dan önce başlayabildiği için Klipper ve
/// bildirim sunucusu gibi servisler gelene kadar beklenir (yoklama yok: NameOwnerChanged).
pub(crate) async fn wait_for_name(conn: &zbus::Connection, name: &'static str) -> zbus::Result<()> {
    use futures_lite::StreamExt;
    let dbus = zbus::fdo::DBusProxy::new(conn).await?;
    let mut changes = dbus.receive_name_owner_changed_with_args(&[(0, name)]).await?;
    if dbus.name_has_owner(zbus::names::BusName::from_static_str(name)?).await? {
        return Ok(());
    }
    while let Some(sig) = changes.next().await {
        if sig.args().is_ok_and(|a| a.new_owner().is_some()) {
            return Ok(());
        }
    }
    Ok(())
}

/// Yalnız `org.ro.Pulse` denetim servisini başlatır (deneme kipi için).
pub fn spawn_control(sink: Sink) {
    std::thread::Builder::new()
        .name("pulse-control".into())
        .spawn(move || {
            async_io::block_on(async {
                match zbus::Connection::session().await {
                    Ok(conn) => {
                        // Bağlantı canlı kalmalı: serve'e kopyası gider.
                        control::serve(conn.clone(), sink).await;
                        std::future::pending::<()>().await;
                    }
                    Err(e) => log("dbus", e),
                }
            })
        })
        .expect("pulse-control iş parçacığı");
}

/// Açık modüllerin kaynaklarını başlatır.
pub fn spawn(config: &Config, sink: Sink) -> Sources {
    let modules = config.modules;
    let game_apps = config.game_apps.clone();
    let (tx, rx) = async_channel::unbounded::<Command>();

    if modules.music || modules.notifications || modules.osd || modules.clipboard || modules.weather || modules.bluetooth {
        let sink = sink.clone();
        std::thread::Builder::new()
            .name("pulse-dbus".into())
            .spawn(move || {
                let ex = Arc::new(async_executor::Executor::new());
                async_io::block_on(ex.run(run_dbus(ex.clone(), modules, sink, rx)));
            })
            .expect("pulse-dbus iş parçacığı");
    }

    {
        let sink = sink.clone();
        std::thread::Builder::new()
            .name("pulse-windows".into())
            .spawn(move || {
                if let Err(e) = windowstate::run(sink, game_apps) {
                    log("pencere", format!("Plasma pencere protokolü kullanılamıyor ({e}); tam ekran algılama KWin betiğine kalıyor"));
                }
            })
            .expect("pulse-windows iş parçacığı");
    }

    Sources { tx }
}

async fn run_dbus(ex: Arc<async_executor::Executor<'static>>, modules: pulse_core::Modules, sink: Sink, rx: async_channel::Receiver<Command>) {
    let session = match zbus::Connection::session().await {
        Ok(c) => c,
        Err(e) => {
            log("dbus", format!("oturum veri yoluna bağlanılamadı: {e}"));
            return;
        }
    };

    // Komutları ilgili kaynaklara dağıtmak için kanallar.
    let (music_tx, music_rx) = async_channel::unbounded();
    let (notif_tx, notif_rx) = async_channel::unbounded();
    let (clip_tx, clip_rx) = async_channel::unbounded();
    let (weather_tx, weather_rx) = async_channel::unbounded();

    ex.spawn(control::serve(session.clone(), sink.clone())).detach();
    ex.spawn(theme::run(session.clone(), sink.clone())).detach();
    if modules.music {
        ex.spawn(mpris::run(session.clone(), sink.clone(), music_rx)).detach();
    }
    if modules.notifications {
        ex.spawn(notifications::run(session.clone(), sink.clone(), notif_rx)).detach();
    }
    if modules.osd {
        ex.spawn(osd::run(sink.clone())).detach();
    }
    if modules.clipboard {
        ex.spawn(clipboard::run(session.clone(), sink.clone(), clip_rx)).detach();
    }
    if modules.bluetooth {
        ex.spawn(bluetooth::run(sink.clone())).detach();
    }
    if modules.weather {
        ex.spawn(weather::run(sink.clone(), weather_rx)).detach();
    }

    while let Ok(cmd) = rx.recv().await {
        let _ = match cmd {
            Command::PlayPause | Command::Next | Command::Previous | Command::SetPosition(_) => music_tx.try_send(cmd),
            Command::InvokeAction(..) | Command::CloseNotification(_) | Command::SetDoNotDisturb(_) => notif_tx.try_send(cmd),
            Command::SetClipboard(_) | Command::ClearClipboard => clip_tx.try_send(cmd),
            Command::FetchWeather => weather_tx.try_send(cmd),
        };
    }
}
