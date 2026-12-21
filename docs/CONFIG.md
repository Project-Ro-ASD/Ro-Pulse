# Ro Pulse ayarları

Pulse'un ayarları KConfig biçimindeki `ro-pulserc` dosyasındadır. Dosyayı Sistem Ayarları › Görünüş ve Stil ›
**Ro Pulse** sayfası (`kcm/`, `kcm_ro_pulse`) yazar; Pulse (`crates/pulse-core/src/config.rs`) okur. Hava durumu
konumu Pulse'a ait değildir: ro-weather ile ortak olan `rorc` dosyasından okunur.

## Dosyalar ve okuma sırası

1. `$XDG_CONFIG_DIRS` içindeki `ro-pulserc` (öntanımlı `/etc/xdg/ro-pulserc`): dağıtım varsayılanları.
2. `$XDG_CONFIG_HOME/ro-pulserc` (öntanımlı `~/.config/ro-pulserc`): kullanıcı ayarları, üstte kalır.

Bilinmeyen ya da hatalı bir değer, o anahtarın aşağıdaki varsayılanına düşer. Ayar sayfası varsayılana eşit
değerleri kullanıcı dosyasına yazmaz (KConfigXT); dosya boşsa her şey varsayılandır. Seçimler sıra numarası olarak
değil, aşağıdaki dizgelerle saklanır. Mantıksal değerler `true` / `false` yazılır.

## `[General]`

| Anahtar | Değerler | Varsayılan | Anlamı |
|---|---|---|---|
| `Enabled` | `true`, `false` | `true` | Ro Pulse'u kullan. `false` iken Pulse açılışta ve ayar yeniden okununca hemen çıkar; sayfa açınca `systemctl --user start ro-pulse` ile başlatır |
| `GameApps` | virgülle ayrılmış uygulama kimlikleri | boş | Tam ekranda oyun sayılacak ek uygulamalar (ada hiç gelmez). Steam/Proton, Wine, gamescope, Lutris, Heroic kendiliğinden tanınır |
| `Surface` | `black`, `gray`, `glass`, `accent`, `ro` | `black` | Ada rengi: siyah, koyu gri, yarı saydam, vurgu tonu, Ro teması (Complementary) |
| `Accent` | `blue`, `green`, `orange`, `purple`, `pink`, `system` | `system` | Vurgu rengi; `system` sistemin vurgu rengini (kdeglobals `[General] AccentColor`, yoksa renk şemasının seçim rengi) izler, değişince ada da hemen değişir |
| `AlbumArt` | `off`, `blur`, `vivid` | `blur` | Müzik çalarken albüm kapağının adanın arkasına yayılması |
| `Shape` | `pill`, `soft` | `pill` | Köşeler: hap ya da yumuşak |
| `Size` | `s`, `m`, `l` | `m` | Boyut (0,875 / 1 / 1,125 kat) |
| `Position` | `left`, `center`, `right`, `free` | `center` | Kenar boyunca konum: sol, orta, sağ. Sol ve sağda ada ekranın ucundan 12 px içeridedir ve içeri doğru büyür. `free`: sürüklenerek bırakılan yer (`PositionX`) |
| `Edge` | `top`, `bottom` | `top` | Adanın durduğu kenar. Altta ada yukarı doğru açılır ve panelin üstünde durur |
| `PositionX` | 0–1 | `0.5` | `Position=free` iken adanın ortası, ekranın kullanılabilir genişliğinin kesri olarak |
| `Output` | bağlayıcı adı (`HDMI-A-1`) ya da boş | boş | Adanın ekranı. Boşsa birincil ekran. Ekran takılı değilse ada birincilde durur, takılınca geri döner |
| `Idle` | `show`, `hide` | `show` | Gösterilecek bir şey yokken ada |
| `MusicView` | `brief`, `always` | `brief` | Müzik varken (çalıyor ya da duraklatılmış) ada: yeni parçada kısa göster ve küçül, ya da parçayı hep göster |
| `Fullscreen` | `show`, `peek`, `never` | `peek` | Etkin pencere ekranı kaplarken: hep göster, olayda kısa göster, hiç gösterme |
| `HandleTimeout` | 1–60 (sn) | `10` | Büyütülmüş ya da tam ekran pencerede ada gizlenince üstte kalan ince çizginin süresi. Süre dolunca çizgi de tamamen kalkar; yeni bir olay (bildirim, ses, parlaklık…) adayı geri getirir, süre baştan başlar. İmleç çizginin üstündeyken süre işlemez |
| `Expand` | `hover`, `click` | `hover` | Açılma: üstüne gelince ya da tıklayınca. Açık adanın çevresinde 50 px'lik görünmez bir pay vardır: içindeki imleç ve tıklamalar adayı kapatmaz. Payın dışına tıklamak adayı kapatır; `hover` iken imleç payın dışına çıkınca ada 1,5 sn sonra küçülür, imleç bu sürede dönerse küçülmez |
| `Animation` | `spring`, `smooth`, `off` | `spring` | Animasyon: yaylı, yumuşak, kapalı |
| `EventDuration` | `s`, `m`, `l` | `m` | Anlık olayların ekranda kalma süresi (0,6 / 1 / 1,6 kat) |
| `VolumeMusicControls` | `true`, `false` | `true` | Müzik çalarken ses göstergesinde parça denetimleri |

### Sürükleme

Ada basılı tutulup 8 px'ten fazla çekilince imleci izler; daha kısa hareket tıklamadır. Açık ada da (düğmelerinin
üstünden bile) çekilebilir, küçülüp imlece takılır. Bırakınca imlecin olduğu ekranın üst ya da alt kenarından yakın
olanına oturur; sola, ortaya ve sağa 28 px kala oraya çekilir. Pulse yalnız `Position`, `Edge`, `PositionX` ve
`Output` anahtarlarını yazar (`kwriteconfig6 --notify`). Tam ekranda, oyunda ve bildirim kartı görünürken
sürüklenmez.

## `[Placement]`

Kontrol Merkezi ile paylaşılan özelliklerin yeri. Değerler `pulse` (yalnız Pulse), `system` (yalnız Kontrol
Merkezi ve Plasma'nın balon/gösterge pencereleri), `both`. Varsayılan `pulse`. `system` olan özellik Pulse'ta
kapalı modül gibidir. Sözleşme ve Kontrol Merkezi tarafı: `docs/PLACEMENT.md`.

| Anahtar | Özellik |
|---|---|
| `Notifications` | Bildirimler (sistem tarafı: bildirim balonları ve Kontrol Merkezi › Bildirimler) |
| `Music` | Müzik (MPRIS; sistem tarafı: Kontrol Merkezi müzik kartı) |
| `Clipboard` | Pano geçmişi (sistem tarafı: Kontrol Merkezi › Pano) |
| `Osd` | Ses, mikrofon, parlaklık ve klavye düzeni göstergeleri (sistem tarafı: Plasma'nın ekran göstergesi) |

Eski `[Modules] Music/Notifications/Osd/Clipboard=false` değerleri `[Placement]` yoksa `system` okunur.

## `[Modules]`

Kapalı modül hiçbir sinyale abone olmaz, sekmesi görünmez. Hepsinin varsayılanı `true`.

| Anahtar | Modül |
|---|---|
| `Weather` | Hava durumu |
| `Timer` | Zamanlayıcı |
| `Bluetooth` | Bluetooth cihazları |

## Hazır ayarlar

Her hazır ayar önce bütün anahtarları varsayılana döndürür, sonra yalnız tablodaki farkları uygular
(`preset()` ve `PRESETS`, `config.rs`; ayar sayfasında aynı tablo `kcm/ropulse.cpp` içinde). Ayar sayfası, o anki
değerler bir hazır ayarla birebir aynıysa o düğmeyi seçili gösterir. Hazır ayarlar `Enabled`, `Output`,
`PositionX` ve `[Placement]` anahtarlarına dokunmaz.

| Ad | Sayfadaki adı | Varsayılandan farkı |
|---|---|---|
| `default` | Varsayılan | yok |
| `simple` | Sade | `Idle=hide`, `AlbumArt=off`, `Size=s`, `Animation=smooth`, `EventDuration=s`; `Weather`, `Timer`, `Bluetooth` kapalı |
| `vivid` | Canlı | `AlbumArt=vivid`, `Accent=pink`, `Size=l`, `EventDuration=l` |
| `focus` | Odak | `Idle=hide`, `Fullscreen=never`, `EventDuration=s`; `Bluetooth` kapalı |
| `panel` | Panel uyumlu | `Surface=gray`, `Shape=soft`, `Position=left`, `Expand=click` |
| `glass` | Cam | `Surface=glass`, `Accent=green`, `Shape=soft`, `Animation=smooth` |
| `ro` | Ro | `Surface=ro`, `AlbumArt=off` |
| `lowpower` | Düşük güç | `Animation=off`, `AlbumArt=off`, `Idle=hide`, `EventDuration=s`; `Weather` kapalı |

Hazır ayar adı dosyaya yazılmaz; yalnız sonuçtaki anahtarlar yazılır.

## Hava durumu: `rorc` (ro-weather ile ortak)

`~/.config/rorc`, Ro widget'larının ortak ayar dosyasıdır (Ro-KDE-SystemSettings'teki "rorc contract"). Pulse bu
dosyadan yalnız okur; Ro Pulse ayar sayfası yalnız `source` anahtarını, KConfig ile yazar. Öteki anahtarlara
dokunulmaz.

| Grup | Anahtar | Tür | Varsayılan | Kim yazar |
|---|---|---|---|---|
| `Weather` | `source` | String | boş | ro-weather, Ro ayar sayfası, Ro Pulse ayar sayfası |
| `Weather` | `temperatureUnit` | Int | `0` (0 Celsius, 1 Fahrenheit) | ro-weather, Ro ayar sayfası |

`source`, KDE hava motorunun kaynak adıdır: `<sağlayıcı>|weather|<yer>|<kimlik>`, örnek
`bbcukmet|weather|Ankara, Turkey, TR|323786`. Boşsa Pulse'un hava sayfası boş kalır. Ayar sayfasındaki
**Varsayılanlar** düğmesi konumu silmez.

Ro Pulse sayfasında konum değişince paneldeki ro-weather yeni konumu bir sonraki açılışında (`rorc`'u okuduğunda)
alır; çalışan widget'a anında gönderilmez.

## Ayarlar değişince

Ayar sayfası Uygula'da önce `rorc`'u (konum değiştiyse), sonra `ro-pulserc`'yi yazar, ardından oturum veri
yolunda şunu çağırır:

- servis `org.ro.Pulse`, yol `/org/ro/Pulse`, arayüz `org.ro.Pulse`, yöntem `Reload` (bağımsız değişken yok)

Çağrı Pulse'u başlatmaz (otomatik başlatma kapalı) ve yanıt beklemez; Pulse çalışmıyorsa hata yok sayılır.
Pulse `Reload` gelince her iki dosyayı yeniden okur.

## Hava yardımcısı: `ro-pulse-weather`

`helpers/weather/`, `/usr/bin/ro-pulse-weather` olarak kurulur. KDE'nin `weather` motorunu (plasma5support)
pencere açmadan kullanır, stdout'a tek satır JSON yazıp kapanır. En geç 12 saniyede vazgeçer.

```
ro-pulse-weather                 rapor
ro-pulse-weather --search METİN  yer arama (bbcukmet)
```

Rapor, `pulse-core`'daki `Weather` yapısıyla aynı alanlardadır:

```json
{"place":"Ankara","icon":"weather-clear-night","condition":"Açık gökyüzü","temperature":2,"feels_like":2,
 "unit":"°C","days":[{"day":"Cum","icon":"weather-clear-night","high":null,"low":-2},
 {"day":"Cmt","icon":"weather-clear","high":5,"low":0}],"credit":"BBC Hava’dan Veriler","fetched":1797613982}
```

- `place`: motorun verdiği yer adının ilk parçası (virgülden önce).
- `icon`, `days[].icon`: freedesktop simge adı; gözlem simgesi yoksa bugünün tahmini.
- `condition`: KDE'nin `plasma_engine_weather` kataloğuyla sistem diline çevrilir, ilk harfi büyük.
- `temperature`, `feels_like`, `high`, `low`: sayı ya da `null`, `rorc` `temperatureUnit`'e göre °C ya da °F,
  bir ondalık basamak. `feels_like` motor veriyorsa onunki (NOAA, Environment Canada), yoksa rüzgâr soğuğu
  (≤ 10 °C, > 4,8 km/sa) ya da sıcaklık indeksi (≥ 27 °C, nem ≥ %40) formülü, ikisi de uymuyorsa sıcaklığın
  kendisi.
- `days`: bugünden başlayarak en çok 4 gün; `day` sistem dilinde kısa gün adı (Türkçe: Cum, Cmt, Paz…).
  Akşam bugünün en yükseği gelmeyebilir (`null`).
- `credit`: motorun kaynak gösterme metni. `fetched`: verinin alındığı an (UNIX saniye).

Arama çıktısı: `[{"name":"Ankara, Turkey, TR","source":"bbcukmet|weather|Ankara, Turkey, TR|323786"}, …]`; yer
bulunamazsa `[]`.

| Çıkış kodu | Anlamı |
|---|---|
| `0` | Başarılı (rapor ya da arama sonucu yazıldı) |
| `1` | Zaman aşımı, motor yok ya da sağlayıcı hatası (iletisi stderr'de) |
| `2` | `rorc [Weather] source` boş ya da geçersiz (yalnız rapor kipinde) |

## Derleme

Fedora 44'te gerekenler: `extra-cmake-modules`, `qt6-qtbase-devel`, `qt6-qtdeclarative-devel`,
`kf6-kconfig-devel`, `kf6-ki18n-devel`, `kf6-kcoreaddons-devel`, `kf6-kcmutils-devel`, `plasma5support-devel`,
`gettext`.

```sh
cmake -S helpers/weather -B out/weather -DCMAKE_INSTALL_PREFIX=/usr && cmake --build out/weather
ctest --test-dir out/weather
cmake -S kcm -B out/kcm -DCMAKE_INSTALL_PREFIX=/usr && cmake --build out/kcm
QT_PLUGIN_PATH="$PWD/out/kcm/bin:$QT_PLUGIN_PATH" kcmshell6 kcm_ro_pulse
```

Ayar sayfasının yer araması için `ro-pulse-weather`'ın `PATH`'te olması gerekir; yoksa sayfa bunu söyler.
