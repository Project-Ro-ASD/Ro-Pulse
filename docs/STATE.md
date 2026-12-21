# Pulse durumu D-Bus'ta (kilit ekranı için)

Karar 2026-12-19 ([Ro-Pulse#2](https://github.com/Project-Ro-ASD/Ro-Pulse/issues/2)). Ekran kilitliyken KWin yalnız
kilit ekranının yüzeylerini çizer, Pulse'un katman yüzeyi görünmez. Bu yüzden ada kilit ekranında Pulse
tarafından değil kilit ekranının kendisi tarafından QML ile çizilir. Gereken durumu Pulse buradan yayımlar.
Kilit ekranı tarafı: [Ro-KDE-Plasma-Login#10](https://github.com/Project-Ro-ASD/Ro-KDE-Plasma-Login/issues/10).

Oturum veri yolu, ad `org.ro.Pulse`, nesne `/org/ro/Pulse`, arayüz `org.ro.Pulse`. Ad sahipsizse Pulse
çalışmıyordur: kilit ekranı kendi medya denetimlerine ve göstergesine döner.

## Alma yolları

- **Özellikler** (salt okunur, aşağıdaki tablo). Değişince `org.freedesktop.DBus.Properties.PropertiesChanged`
  yalnız değişen özelliklerle yayılır.
- **`Snapshot() → a{sv}`**: tüm özellikler tek sözlükte, anahtarlar özellik adları.
- **Sinyal `StateChanged(a{sv})`**: her değişiklikte `Snapshot()` ile aynı sözlük. Kilit ekranı açılışta bir
  kez `Snapshot()` çağırıp sonra yalnız bu sinyali dinleyebilir.

Yalnız zamanın akışı (çalan parçanın konumu, çalışan zamanlayıcı) değişiklik sayılmaz; o yüzden saniyede bir
sinyal gelmez. Alıcı konumu ve kalan süreyi kendisi ilerletir (aşağıda).

## Özellikler

| Özellik | Tür | Anlamı |
|---|---|---|
| `View` | `s` | Çizilecek görünüm: `Idle`, `Intro`, `Music`, `Timer`, `Volume`, `VolumeMusic`, `Microphone`, `Brightness`, `KeyboardBrightness`, `KeyboardLayout`, `OsdText`, `Clipboard`, `Device`, `Notification`, `Open` |
| `Page` | `s` | `View` = `Open` iken açık sayfa (`music`, `notifications`, `weather`, `clipboard`, `timer`), yoksa boş |
| `Visible` | `b` | Pulse'un kendi yüzeyi görünür mü (tam ekran, "boştayken gizle" kuralları) |
| `Locked` | `b` | Ekran kilitli ya da kilitleniyor |
| `Music` | `a{sv}` | Müzik yoksa boş. `identity` s, `title` s, `artist` s, `art` s (yerel kapak dosyası ya da boş), `playback` s (`playing`, `paused`), `length_us` x, `position_us` x, `rate` d, `can_next` b, `can_previous` b |
| `Volume` | `y` | 0–100 |
| `Microphone` | `y` | 0–100 |
| `Brightness` | `y` | 0–100 |
| `KeyboardBrightness` | `y` | 0–100 |
| `Layout` | `s` | Klavye düzeni |
| `OsdText` | `a{ss}` | `icon`, `text`: Plasma'nın genel metin göstergesi |
| `Timer` | `a{sv}` | Zamanlayıcı yoksa boş. `total_ms` t, `remaining_ms` t, `running` b |
| `Notifications` | `a{sv}` | `unread` u, `dnd` b, `popup` a{sv}: gösterilen kart varsa `app` s, `icon` s, `urgency` s (`low`, `normal`, `critical`), yoksa boş |
| `Device` | `a{sv}` | Son bağlanan Bluetooth cihazı, yoksa boş. `name` s, `kind` s (`headphones`, `speaker`, `other`), `battery` i (bilinmiyorsa -1) |
| `Style` | `a{ss}` | `ro-pulserc` görünümü: `surface`, `accent`, `shape`, `size`, `position`, `art`, `animation` (değerler `docs/CONFIG.md`; sürüklenen adada `position` en yakın `left`/`center`/`right` olur) |

`View` sırası Pulse'unkiyle aynı: anlık olay (ses, bildirim…) varsa o, yoksa açık ada, yoksa `Music`, `Timer`
ya da `Idle`. `Intro`, müzik başlarken ya da parça değişince kısa süre gösterilen kapak + parça görünümüdür.

**Zamanın akışı.** `position_us` ve `remaining_ms`, durumun yayımlandığı (ya da `Snapshot()`/özellik okunduğu)
andaki değerdir. `playback` = `playing` iken konum `rate` hızıyla ilerler; `running` iken kalan süre azalır.
Alıcı bu değerleri aldığı andan sonra kendisi ilerletir. Atlama, duraklatma ve parça değişimi yeni bir sinyal
getirir.

**Vurgu renkleri** (`Style.accent`): `blue` #3daee9, `green` #5fd38a, `orange` #f6a04d, `purple` #b48ef0,
`pink` #f277a8, `system` sistem vurgusu (`kdeglobals` `[General] AccentColor`, yoksa
`[Colors:Selection] BackgroundNormal`, o da yoksa #3daee9). Varsayılan `system`.

## Yöntemler

| Yöntem | Ne yapar |
|---|---|
| `PlayPause()` | Seçili oynatıcıda çal/duraklat |
| `Next()`, `Previous()` | Sonraki / önceki parça |
| `TimerToggle()` | Zamanlayıcıyı duraklat / sürdür |
| `DismissPopup()` | Gösterilen bildirim kartını kapat (bildirim geçmişte kalır) |

Bunlar kilitliyken güvenlidir: veri göstermez, yalnız müzik ve zamanlayıcıyı yönetir. Eski yöntemler
(`Toggle`, `Open`, `OpenPage`, `Close`, `Reload`, `Placement`, `SetCovered`) `control.rs` başında.

## Gizlilik

- Bildirim **başlığı ve metni**, **pano** içeriği ve **hava durumu** hiçbir zaman yayımlanmaz, ekran açıkken de.
  Kilit isteği ile kilidin tamamlanması arasında kilit ekranı zaten açılmış olabilir; içerik hiç
  yayımlanmadığından bu aralıkta da sızmaz. Kartta yalnız uygulama adı, simgesi ve önemi vardır; kilit ekranı
  onu kendi bildirim ayarlarına göre gösterir ya da göstermez.
- Kilitliyken `View` `Clipboard` ya da `Open` olmaz; kalıcı görünüm (`Music`, `Timer`, `Idle`) yayımlanır.
- Kilit durumu: `org.freedesktop.ScreenSaver` `ActiveChanged(b)` ve açılışta `GetActive()`. `ActiveChanged(true)`
  kilit tamamlanınca gelir, kilit ekranı ondan önce açılır. Bu yüzden `org.kde.screensaver` `AboutToLock`
  geldiğinde de kilitli sayılır. Kilit gerçekleşmezse 10 sn sonra `GetActive()` ile düzeltilir.

## Elle deneme

```sh
busctl --user introspect org.ro.Pulse /org/ro/Pulse org.ro.Pulse
busctl --user call org.ro.Pulse /org/ro/Pulse org.ro.Pulse Snapshot
busctl --user get-property org.ro.Pulse /org/ro/Pulse org.ro.Pulse Music
dbus-monitor "type='signal',sender='org.ro.Pulse',member='StateChanged'"
busctl --user call org.ro.Pulse /org/ro/Pulse org.ro.Pulse PlayPause
```
