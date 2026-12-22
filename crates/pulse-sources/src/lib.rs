// SPDX-License-Identifier: GPL-3.0-or-later
//! Ro Pulse veri kaynakları.
//!
//! Her kaynak KDE'nin ya da freedesktop'un kendi arayüzünü dinler ve çekirdeğe [`pulse_core::Event`]
//! gönderir. Yoklama yok: hepsi sinyalle çalışır. Kapalı modülün kaynağı hiç başlatılmaz.
//!
//! Tüm D-Bus kaynakları tek bir iş parçacığında, tek bir async yürütücüde çalışır. Pencere durumu Wayland
//! olay kuyruğu için kendi iş parçacığını kullanır.

use std::sync::Arc;

use pulse_core::{Config, Event, Output, Rect};

mod areas;
mod bluetooth;
mod clipboard;
mod control;
mod mpris;
mod notifications;
mod osd;
pub mod place;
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
    /// Takılı ekranlar belli oldu ya da değişti; ilki birincil. Boş: ekran yok.
    Outputs(Vec<Output>),
    /// Ekranların panellerden kalan alanı (bağlayıcı adı, masaüstü koordinatı).
    Areas(Vec<(String, Rect)>),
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
    /// Verilen ekranların kullanılabilir alanını iste.
    QueryAreas(Vec<Output>),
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

/// Akışı, `work` başka bir yanıt beklerken de okur ve öğeleri kanala aktarır; biri bitince biter.
///
/// zbus bir sinyal kuyruğu dolunca bütün bağlantıyı okumayı durdurur. Sinyali işlerken aynı bağlantıdan yanıt
/// bekleyen bir döngü bu yüzden kalıcı olarak kilitlenir: yanıt, dolu kuyruğun arkasında kalır.
pub(crate) async fn pump<S, W>(mut stream: S, tx: async_channel::Sender<S::Item>, work: W) -> W::Output
where
    S: futures_lite::Stream + Unpin,
    W: std::future::Future,
{
    use futures_lite::StreamExt;
    let drain = async {
        while let Some(item) = stream.next().await {
            if tx.try_send(item).is_err() {
                break;
            }
        }
        // Akış bitti: kalan öğeler işlenince `work` da kanalın kapandığını görür.
        tx.close();
        std::future::pending().await
    };
    futures_lite::future::or(work, drain).await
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
            Command::QueryAreas(outputs) => {
                ex.spawn(areas::query(session.clone(), sink.clone(), outputs)).detach();
                Ok(())
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Yanıtı ancak akış boşalınca gelen iş: `pump` olmadan (kuyruk 1 öğelik) hiç bitmez.
    #[test]
    fn pump_drains_the_stream_while_work_waits() {
        async_io::block_on(async {
            let (signal_tx, signal_rx) = async_channel::bounded::<u32>(1);
            let (reply_tx, reply_rx) = async_channel::bounded::<()>(1);
            // Veri yolu okuyucusu: önce 200 sinyal, yanıt en arkada.
            let bus = async {
                for i in 0..200 {
                    signal_tx.send(i).await.unwrap();
                }
                reply_tx.send(()).await.unwrap();
                std::future::pending::<Vec<u32>>().await
            };
            let (tx, rx) = async_channel::unbounded();
            let work = async {
                let first = rx.recv().await.unwrap();
                reply_rx.recv().await.unwrap();
                let mut all = vec![first];
                while all.len() < 200 {
                    all.push(rx.recv().await.unwrap());
                }
                all
            };
            let timeout = async {
                async_io::Timer::after(std::time::Duration::from_secs(5)).await;
                panic!("kilitlendi");
            };
            let done = futures_lite::future::or(pump(Box::pin(signal_rx), tx, work), futures_lite::future::or(bus, timeout)).await;
            assert_eq!(done, (0..200).collect::<Vec<_>>());
        });
    }
}
