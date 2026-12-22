// SPDX-License-Identifier: GPL-3.0-or-later
//! Müzik: MPRIS (`org.mpris.MediaPlayer2.*`).
//!
//! Tüm oynatıcıların `PropertiesChanged` ve `Seeked` sinyalleri tek bir eşleşme kuralıyla dinlenir. Etkin
//! oynatıcı: en son "Playing" olan; çalan yoksa en son duraklatılan. Konum yoklanmaz: bir kez okunur, çekirdek
//! geçen süre ve `Rate` ile hesaplar, `Seeked` gelince düzeltir. Uzunluk parça başlarken bilinmiyorsa birkaç kez
//! yeniden okunur (bkz. `RECHECK`).
//!
//! Kapak (`mpris:artUrl`): `file://` doğrudan; `http(s)://` bir kez indirilip `~/.cache/ro-pulse/art/`'a konur.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures_lite::StreamExt;
use pulse_core::event::{Music, Playback};
use pulse_core::Event;
use zbus::fdo::{DBusProxy, PropertiesProxy};
use zbus::message::Type;
use zbus::names::InterfaceName;
use zbus::zvariant::{ObjectPath, OwnedValue};
use zbus::{MatchRule, MessageStream, Proxy};

use crate::{Command, Msg, Sink, log};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// Uzunluğu verilmeyen parçada özelliklerin yeniden okunma aralıkları. Bazı oynatıcılar süreyi parça başladıktan
/// sonra öğrenir ama `Metadata` değişti diye bildirmez (Ro-Music 0.1.2). Hepsi boşa çıkarsa parça değişene kadar
/// bir daha okunmaz.
const RECHECK: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(3), Duration::from_secs(10)];

struct Player {
    name: String,
    unique: String,
    identity: String,
    desktop_entry: String,
    props: HashMap<String, OwnedValue>,
    position_us: i64,
    /// Son "Playing" ya da "Paused" olduğu an; etkin oynatıcı seçimi için.
    last_active: Option<Instant>,
    art: Option<PathBuf>,
}

impl Player {
    fn playback(&self) -> Playback {
        match self.props.get("PlaybackStatus").and_then(|v| <&str>::try_from(v).ok()) {
            Some("Playing") => Playback::Playing,
            Some("Paused") => Playback::Paused,
            _ => Playback::Stopped,
        }
    }

    fn meta(&self) -> HashMap<String, OwnedValue> {
        metadata(&self.props)
    }

    fn music(&self) -> Music {
        let meta = self.meta();
        let s = |k: &str| meta.get(k).and_then(|v| <&str>::try_from(v).ok()).unwrap_or("").to_owned();
        let artist = meta
            .get("xesam:artist")
            .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
            .map(|a| a.join(", "))
            .unwrap_or_default();
        let b = |k: &str| self.props.get(k).and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
        let mut title = s("xesam:title");
        if title.is_empty() {
            title = s("xesam:url").rsplit('/').next().unwrap_or_default().to_owned();
        }
        Music {
            player: self.name.clone(),
            identity: self.identity.clone(),
            desktop_entry: self.desktop_entry.clone(),
            playback: self.playback(),
            title,
            artist,
            art: self.art.clone(),
            length_us: length(&meta).unwrap_or(0),
            position_us: self.position_us,
            rate: self.props.get("Rate").and_then(|v| f64::try_from(v).ok()).unwrap_or(1.0),
            can_next: b("CanGoNext"),
            can_previous: b("CanGoPrevious"),
            can_seek: b("CanSeek") && track_id(&meta).is_some(),
        }
    }

    fn art_url(&self) -> Option<String> {
        self.meta().get("mpris:artUrl").and_then(|v| <&str>::try_from(v).ok()).map(str::to_owned).filter(|s| !s.is_empty())
    }
}

struct State {
    conn: zbus::Connection,
    sink: Sink,
    players: Vec<Player>,
    last_sent: Option<Music>,
}

fn metadata(props: &HashMap<String, OwnedValue>) -> HashMap<String, OwnedValue> {
    props
        .get("Metadata")
        .and_then(|v| HashMap::<String, OwnedValue>::try_from(v.try_clone().ok()?).ok())
        .unwrap_or_default()
}

/// Parçanın uzunluğu (mikrosaniye); oynatıcı vermiyorsa ya da 0 veriyorsa `None`.
fn length(meta: &HashMap<String, OwnedValue>) -> Option<i64> {
    meta.get("mpris:length")
        .and_then(|v| i64::try_from(v).ok().or_else(|| u64::try_from(v).ok().and_then(|u| i64::try_from(u).ok())))
        .filter(|l| *l > 0)
}

/// `SetPosition`'ın istediği parça kimliği. `NoTrack` "çalan parça yok" demektir.
fn track_id(meta: &HashMap<String, OwnedValue>) -> Option<ObjectPath<'static>> {
    meta.get("mpris:trackid")
        .and_then(|v| ObjectPath::try_from(v.try_clone().ok()?).ok())
        .filter(|p| p.as_str() != "/org/mpris/MediaPlayer2/TrackList/NoTrack")
}

impl State {
    async fn add(&mut self, name: &str) {
        if self.players.iter().any(|p| p.name == name) {
            return;
        }
        let Ok(dbus) = DBusProxy::new(&self.conn).await else { return };
        let Ok(unique) = dbus.get_name_owner(name.try_into().unwrap_or_else(|_| unreachable!())).await else { return };
        let mut p = Player {
            name: name.to_owned(),
            unique: unique.to_string(),
            identity: String::new(),
            desktop_entry: String::new(),
            props: HashMap::new(),
            position_us: 0,
            last_active: None,
            art: None,
        };
        if let Ok(props) = self.props(name).await {
            if let Ok(all) = props.get_all(iface(PLAYER)).await {
                p.props = all;
            }
            if let Ok(v) = props.get(iface("org.mpris.MediaPlayer2"), "Identity").await {
                p.identity = String::try_from(v).unwrap_or_default();
            }
            if let Ok(v) = props.get(iface("org.mpris.MediaPlayer2"), "DesktopEntry").await {
                p.desktop_entry = String::try_from(v).unwrap_or_default();
            }
        }
        p.position_us = p.props.get("Position").and_then(|v| i64::try_from(v).ok()).unwrap_or(0);
        if p.playback() != Playback::Stopped {
            p.last_active = Some(Instant::now());
        }
        self.players.push(p);
        let idx = self.players.len() - 1;
        self.resolve_art(idx).await;
    }

    async fn props(&self, name: &str) -> zbus::Result<PropertiesProxy<'static>> {
        PropertiesProxy::builder(&self.conn).destination(name.to_owned())?.path(PATH)?.build().await
    }

    async fn refresh_position(&mut self, idx: usize) {
        let name = self.players[idx].name.clone();
        if let Ok(props) = self.props(&name).await {
            if let Ok(v) = props.get(iface(PLAYER), "Position").await {
                self.players[idx].position_us = i64::try_from(v).unwrap_or(0);
            }
        }
    }

    /// Çalan parçanın uzunluğu bilinmiyorsa hangi parça olduğu (oynatıcı, başlık).
    fn unknown_length(&self) -> Option<(String, String)> {
        let m = self.active().filter(|p| p.playback() == Playback::Playing)?.music();
        (m.length_us == 0).then_some((m.player, m.title))
    }

    /// Oynatıcının tüm özelliklerini yeniden okur.
    async fn reread(&mut self, name: &str) {
        let Ok(props) = self.props(name).await else { return };
        let Ok(all) = props.get_all(iface(PLAYER)).await else { return };
        let Some(p) = self.players.iter_mut().find(|p| p.name == name) else { return };
        p.position_us = all.get("Position").and_then(|v| i64::try_from(v).ok()).unwrap_or(p.position_us);
        p.props = all;
    }

    async fn resolve_art(&mut self, idx: usize) {
        let url = self.players[idx].art_url();
        self.players[idx].art = match url {
            None => None,
            Some(u) if u.starts_with("file://") => Some(PathBuf::from(percent_decode(&u["file://".len()..]))),
            Some(u) if u.starts_with("http://") || u.starts_with("https://") => blocking::unblock(move || download(&u)).await,
            Some(_) => None,
        };
    }

    fn active(&self) -> Option<&Player> {
        self.players
            .iter()
            .filter(|p| p.playback() == Playback::Playing)
            .max_by_key(|p| p.last_active)
            .or_else(|| self.players.iter().filter(|p| p.playback() == Playback::Paused).max_by_key(|p| p.last_active))
    }

    fn publish(&mut self) {
        let now = self.active().map(Player::music);
        // Konum farkı tek başına yeniden gönderim gerektirmez (Seeked ayrı gider).
        let same = match (&now, &self.last_sent) {
            (Some(a), Some(b)) => Music { position_us: 0, ..a.clone() } == Music { position_us: 0, ..b.clone() },
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        match &now {
            Some(m) => (self.sink)(Msg::Event(Event::MusicChanged(m.clone()))),
            None => (self.sink)(Msg::Event(Event::MusicGone)),
        }
        self.last_sent = now;
    }
}

fn iface(s: &'static str) -> InterfaceName<'static> {
    InterfaceName::from_static_str_unchecked(s)
}

pub async fn run(conn: zbus::Connection, sink: Sink, commands: async_channel::Receiver<Command>) {
    if let Err(e) = run_inner(conn, sink, commands).await {
        log("müzik", e);
    }
}

async fn run_inner(conn: zbus::Connection, sink: Sink, commands: async_channel::Receiver<Command>) -> zbus::Result<()> {
    let dbus = DBusProxy::new(&conn).await?;
    let owners = dbus.receive_name_owner_changed().await?;
    let changed_rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .path(PATH)?
        .build();
    let seeked_rule = MatchRule::builder().msg_type(Type::Signal).interface(PLAYER)?.member("Seeked")?.path(PATH)?.build();
    let changed = MessageStream::for_match_rule(changed_rule, &conn, Some(64)).await?;
    let seeked = MessageStream::for_match_rule(seeked_rule, &conn, Some(16)).await?;

    let signals = owners
        .map(Ev::Owner)
        .race(changed.filter_map(Result::ok).map(Ev::Changed))
        .race(seeked.filter_map(Result::ok).map(Ev::Seeked));
    let (tx, rx) = async_channel::unbounded();
    crate::pump(Box::pin(signals), tx, follow(conn, dbus, sink, commands, rx)).await
}

enum Ev {
    Owner(zbus::fdo::NameOwnerChanged),
    Changed(zbus::Message),
    Seeked(zbus::Message),
    Cmd(Command),
    Recheck,
    End,
}

/// Oynatıcıları okur ve sinyalleri işler.
async fn follow(
    conn: zbus::Connection,
    dbus: DBusProxy<'_>,
    sink: Sink,
    commands: async_channel::Receiver<Command>,
    signals: async_channel::Receiver<Ev>,
) -> zbus::Result<()> {
    let mut st = State { conn: conn.clone(), sink, players: Vec::new(), last_sent: None };
    for name in dbus.list_names().await? {
        if name.as_str().starts_with(PREFIX) {
            st.add(name.as_str()).await;
        }
    }
    st.publish();

    // Uzunluğu bilinmeyen parça ve sıradaki yeniden okuma (bkz. RECHECK).
    let mut unknown: Option<(String, String)> = None;
    let mut tries = 0;
    let mut recheck_at: Option<Instant> = None;

    loop {
        let now_unknown = st.unknown_length();
        if now_unknown != unknown {
            unknown = now_unknown;
            tries = 0;
            recheck_at = unknown.as_ref().map(|_| Instant::now() + RECHECK[0]);
        }
        let ev = futures_lite::future::or(
            async { signals.recv().await.unwrap_or(Ev::End) },
            futures_lite::future::or(
                async { commands.recv().await.map_or(Ev::End, Ev::Cmd) },
                async {
                    match recheck_at {
                        Some(t) => async_io::Timer::at(t).await,
                        None => std::future::pending().await,
                    };
                    Ev::Recheck
                },
            ),
        )
        .await;

        match ev {
            Ev::End => break,
            Ev::Recheck => {
                tries += 1;
                recheck_at = RECHECK.get(tries).map(|d| Instant::now() + *d);
                if let Some((name, _)) = &unknown {
                    st.reread(name).await;
                    st.publish();
                }
            }
            Ev::Owner(sig) => {
                let Ok(args) = sig.args() else { continue };
                let name = args.name().as_str();
                if !name.starts_with(PREFIX) {
                    continue;
                }
                st.players.retain(|p| p.name != name);
                if args.new_owner().is_some() {
                    st.add(name).await;
                }
                st.publish();
            }
            Ev::Changed(msg) => {
                let Some(sender) = msg.header().sender().map(|s| s.to_string()) else { continue };
                let Some(idx) = st.players.iter().position(|p| p.unique == sender) else { continue };
                let Ok((iface_name, props, _)) =
                    msg.body().deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
                else {
                    continue;
                };
                if iface_name == "org.mpris.MediaPlayer2" {
                    if let Some(v) = props.get("Identity") {
                        st.players[idx].identity = String::try_from(v.try_clone()?).unwrap_or_default();
                    }
                    st.publish();
                    continue;
                }
                if iface_name != PLAYER {
                    continue;
                }
                let old_art = st.players[idx].art_url();
                let meta_changed = props.contains_key("Metadata");
                let status_changed = props.contains_key("PlaybackStatus");
                st.players[idx].props.extend(props);
                if status_changed {
                    if st.players[idx].playback() != Playback::Stopped {
                        st.players[idx].last_active = Some(Instant::now());
                    }
                }
                if meta_changed || status_changed {
                    st.refresh_position(idx).await;
                }
                if st.players[idx].art_url() != old_art {
                    st.resolve_art(idx).await;
                }
                st.publish();
            }
            Ev::Seeked(msg) => {
                let Some(sender) = msg.header().sender().map(|s| s.to_string()) else { continue };
                let Ok((pos,)) = msg.body().deserialize::<(i64,)>() else { continue };
                if let Some(p) = st.players.iter_mut().find(|p| p.unique == sender) {
                    p.position_us = pos;
                }
                if st.active().is_some_and(|p| p.unique == sender) {
                    (st.sink)(Msg::Event(Event::MusicSeeked(pos)));
                }
            }
            Ev::Cmd(cmd) => {
                let Some(name) = st.active().map(|p| p.name.clone()) else { continue };
                let r = match cmd {
                    Command::PlayPause => call(&conn, &name, "PlayPause", &()).await,
                    Command::Next => skip(&st, &name, true).await,
                    Command::Previous => skip(&st, &name, false).await,
                    Command::SetPosition(us) => set_position(&st, &name, us).await,
                    _ => continue,
                };
                if let Err(e) = r {
                    log("müzik", format!("{cmd:?}: {e}"));
                }
            }
        }
    }
    Ok(())
}

async fn call<B>(conn: &zbus::Connection, name: &str, method: &str, body: &B) -> zbus::Result<()>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    Proxy::new(conn, name, PATH, PLAYER).await?.call_method(method, body).await.map(|_| ())
}

/// Sonraki / önceki parça. Tarayıcıdaki videolar (YouTube) çoğu zaman `CanGoNext`/`CanGoPrevious` vermez:
/// sayfa Media Session'a parça geçişi bildirmedikçe Firefox `Next`'i "şu an kullanılamaz" diye reddeder. O zaman
/// sarılabiliyorsa öncekinde başa, sonrakinde sona gidilir: video biter, YouTube'un otomatik oynatması
/// sıradakine geçer. Yetenekler o an okunur (her oynatıcı değişikliğini sinyalle bildirmez).
///
/// `SetPosition` kullanılır, `Seek` değil: YouTube konum bildirmeyi çoğu zaman keser (Firefox `Position` 0,
/// `mpris:length` yok verir) ve göreli `Seek` o zaman hiçbir şey yapmaz; mutlak `SetPosition` ise çalışır. Uzunluk
/// bilinmiyorsa sona gitmek için çok ileri bir konum verilir, Firefox videonun sonuna kırpar.
async fn skip(st: &State, name: &str, next: bool) -> zbus::Result<()> {
    let props = st.props(name).await?.get_all(iface(PLAYER)).await?;
    let b = |k: &str| props.get(k).and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
    let (can, method) = if next { (b("CanGoNext"), "Next") } else { (b("CanGoPrevious"), "Previous") };
    let meta = metadata(&props);
    let (true, false, Some(track)) = (b("CanSeek"), can, track_id(&meta)) else {
        return call(&st.conn, name, method, &()).await;
    };
    let target = if next { length(&meta).unwrap_or(FAR_END_US) } else { 0 };
    call(&st.conn, name, "SetPosition", &(track, target)).await
}

/// İlerleme çubuğundan sarma. Parça kimliği o an okunur: arada parça değiştiyse oynatıcı eski kimliği yok sayardı.
async fn set_position(st: &State, name: &str, us: i64) -> zbus::Result<()> {
    let meta = metadata(&st.props(name).await?.get_all(iface(PLAYER)).await?);
    let Some(track) = track_id(&meta) else { return Ok(()) };
    let target = us.clamp(0, length(&meta).unwrap_or(i64::MAX));
    call(&st.conn, name, "SetPosition", &(track, target)).await
}

/// Uzunluğu bilinmeyen videoda "sona git" konumu: 24 saat.
const FAR_END_US: i64 = 24 * 3600 * 1_000_000;

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("zz"), 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn cache_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|d| d.join("ro-pulse"))
}

/// Uzak kapağı bir kez indirir; aynı adres için önbellekteki dosyayı döndürür. En çok 4 MiB.
fn download(url: &str) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let dir = cache_dir()?.join("art");
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    let path = dir.join(format!("{:016x}", h.finish()));
    if path.exists() {
        return Some(path);
    }
    std::fs::create_dir_all(&dir).ok()?;
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(6))).build().new_agent();
    let mut resp = agent.get(url).call().ok()?;
    let bytes = resp.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec().ok()?;
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes).ok()?;
    std::fs::rename(&tmp, &path).ok()?;
    prune(&dir);
    Some(path)
}

/// Önbellekte en çok 64 kapak tutar; eskileri siler.
fn prune(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = rd.filter_map(Result::ok).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if files.len() <= 64 {
        return;
    }
    files.sort();
    for (_, p) in files.iter().take(files.len() - 64) {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn meta(pairs: Vec<(&str, Value<'_>)>) -> HashMap<String, OwnedValue> {
        pairs.into_iter().map(|(k, v)| (k.to_owned(), v.try_to_owned().unwrap())).collect()
    }

    #[test]
    fn uzunluk_ve_parca_kimligi() {
        assert_eq!(length(&meta(vec![("mpris:length", Value::from(214_000_000_i64))])), Some(214_000_000));
        assert_eq!(length(&meta(vec![("mpris:length", Value::from(5_u64))])), Some(5), "işaretsiz de olur");
        assert_eq!(length(&meta(vec![("mpris:length", Value::from(0_i64))])), None, "0: bilinmiyor");
        assert_eq!(length(&meta(vec![])), None);
        let id = |p: &'static str| track_id(&meta(vec![("mpris:trackid", Value::from(ObjectPath::try_from(p).unwrap()))]));
        assert!(id("/org/roasd/RoMusic/track/1").is_some());
        assert!(id("/org/mpris/MediaPlayer2/TrackList/NoTrack").is_none());
    }

    #[test]
    fn yuzde_kodlamasi_cozulur() {
        assert_eq!(super::percent_decode("/home/a/M%C3%BCzik/kapak%20(1).jpg"), "/home/a/Müzik/kapak (1).jpg");
        assert_eq!(super::percent_decode("/a%2"), "/a%2");
    }
}
