# Ro Pulse mimarisi

Bu belge Ro Pulse'un nasıl kurulduğunu ve neden böyle kurulduğunu anlatır. Kararlar tarihleriyle yazılır;
değişen karar silinmez, üstü çizilip yenisi eklenir.

## 1. Amaç ve ilk hedef

Ro Pulse, ekranın üst ortasında duran, olaylara göre genişleyip daralan bir "ada"dır. Uzun vadede Control
Center'daki medya, bildirim, pano ve hava durumu işlerini devralması düşünülüyor.

**İlk hedef (2026-12-18):** Pulse'u Plasma'nın hiçbir parçasını değiştirmeden **bağımsız** çalıştırmak, bir
VM'de kullanışlılığını ve kaynak tüketimini ölçmek. Devam ya da dur kararı bu ölçüme göre verilir. Bu aşamada:

- Control Center'dan hiçbir şey kaldırılmaz.
- Plasma'nın kendi ses/parlaklık göstergesi ve bildirim balonları da çıkmaya devam eder (çift gösterim bilerek
  kabul edilir).
- Ro-KDE-Plasma-Workspace ve Ro-KDE-KWin depolarına dokunulmaz.

## 2. İlkeler

1. **Yok denecek kadar az kaynak.** Boştayken sıfır CPU, sıfır çizim. Yoklama (polling) yok; her şey sinyalle
   gelir. Bellek ölçülür ve belgelenir (`docs/MEASUREMENTS.md`).
2. **Yoldan çekil.** Yalnız adanın kendi alanı tıklama alır; saydam kalan yer alttaki pencereye geçer. Ekranı
   kaplayan pencerede ada gizlenir.
3. **Tek yüzey, çok durum.** Ada tek bir katman yüzeyidir; içerik değişir, şekil yaylı animasyonla değişir.
4. **Çökerse masaüstü etkilenmez.** Ayrı süreçtir; Plasma kabuğuna ya da KWin'e gömülmez.
5. **KDE'nin verisi, Ro'nun yüzeyi.** Veri KDE'nin kendi D-Bus arayüzlerinden ve motorlarından okunur; Pulse
   yeni bir arka uç yazmaz.

## 3. Teknoloji

| Karar | Seçim | Tarih |
|---|---|---|
| Dil | Rust | 2026-12-18 |
| Arayüz çatısı | [Rune](https://github.com/anomalyco/rune), belirli bir `dev` sürümüne sabitlenir | 2026-12-18 |
| Ekrana yerleşme | Wayland `wlr-layer-shell` (KWin destekler), Rune overlay yüzeyi | 2026-12-18 |
| D-Bus | `zbus` | 2026-12-18 |
| Ayar sayfası | C++/QML KCM, Sistem Ayarları › Görünüş ve Stil › Ro Pulse | 2026-12-18 |
| Görünüm | İlk taslak (v3): siyah hap, bulanık albüm kapağı, yaylı animasyon. Ro-Theme'den bağımsız; Ro renkleri bir seçenek | 2026-12-17 |

**Neden Rust ve Rune:** düşük bellek hedefi. Rune kendi çizicisini, yazı ve yay animasyonlarını taşır;
Wayland katman yüzeyi, yalnız belli bölgelerin tıklama alması, KWin bulanıklığı ve kesirli ölçek desteği
hazırdır. Vulkan yoksa CPU ile çizer (VM için önemli).

**Riskler:** Rune yayın öncesi bir proje; sürüm sabitlenir ve bilinçli güncellenir. RPM'in ağsız
derlenebilmesi için bağımlılıklar `cargo vendor` ile kaynak paketine konur.

## 4. Bileşenler

```
ro-pulse (tek süreç, Rust)
├── pulse-core      durum makinesi, öncelik kuralları, ayarlar (ro-pulserc), D-Bus servisi org.ro.Pulse
├── pulse-sources   veri kaynakları; her biri açılıp kapanabilir, kapalıysa hiçbir sinyale abone olmaz
│   ├── mpris          müzik (org.mpris.MediaPlayer2.*)
│   ├── osd            Plasma'nın gösterge çağrılarını izler (org.kde.osdService): ses, mikrofon,
│   │                  parlaklık, klavye düzeni
│   ├── notifications  bildirim izleyicisi (Plasma bildirim sunucusu)
│   ├── clipboard      Klipper (org.kde.klipper)
│   ├── bluetooth      BlueZ (org.bluez, sistem veri yolu)
│   ├── windowstate    tam ekran / büyütülmüş pencere (bkz. §5)
│   ├── weather        hava yardımcısını çağırır (bkz. §6)
│   └── timer          adanın kendi sayacı
└── pulse-ui        Rune ile ada: görünümler, animasyonlar, girdi bölgesi

ro-pulse-weather   (ayrı küçük C++ program, isteğe bağlı çalışır, bkz. §6)
kcm_ro_pulse       (C++/QML Sistem Ayarları sayfası)
```

Kaynaklar çekirdeğe yalnız olay gönderir (`Event::Volume(62)` gibi); çekirdek hangi görünümün gösterileceğine
karar verir; arayüz yalnız çizer. Böylece kaynaklar ve arayüz ayrı ayrı test edilir.

## 5. Tam ekran algılama (karar 2026-12-18)

- **Asıl yol:** Plasma'nın pencere yönetimi Wayland protokolü (`org_kde_plasma_window_management`), Rust'tan
  doğrudan. KDE'nin görev yöneticisi kitaplığı da bunu kullanır. Etkin pencerenin büyütülmüş / tam ekran
  durumu ve adanın altına giren pencere buradan öğrenilir. KWin protokolü yalnız izinli istemcilere açar;
  izin `.desktop` dosyasındaki `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management` satırıyla verilir.
  **VM'de doğrulanacak.**
- **Yedek yol:** küçük bir KWin betiği pencere değişimini D-Bus ile `org.ro.Pulse`'a bildirir. ro-pulse
  paketiyle kurulur.
- **Neden bu depoda:** Ro-KDE-KWin ve Ro-KDE-Plasma-Workspace, KDE kaynağını Ro yamalarıyla yeniden derleyen
  depolardır. Bu parça bir yama değil, yeni koddur.

### Sürükleme

Katman yüzeyi yerini ve imlecin masaüstündeki konumunu bilmez. Basılan ada yüzeyi yerinde kalır (KWin düğme
basılıyken hareketi, imleç başka ekrana geçse de ona yollar); görünen, tıklama almayan ikinci bir yüzeydir ve kenar
boşluğuyla taşınır (`crates/pulse-ui/src/drag.rs`). Hesaplar `pulse-core/src/dock.rs`'te. Panellerden kalan alan
plasmashell'in `StrutManager`'ından gelir; o, yüzen panelin boşluğunu da saydığı için boyutu KWin'den alınır (içeriksiz
bir katman yüzeyine önerilen boyut, `areas.rs`). Ekranların adı ve yeri `wl_output` ile `xdg_output`'tan gelir.

### Ekranı kaplayan pencere (kararlar 2026-12-18/19, VM testlerinden sonra)

- **Tutamaç:** ada gizliyken üst ortada minik siyah bir bar durur (ayrı, 120 × 14 pt katman yüzeyi). Üstüne
  gelince 0,15 sn beklemeyle ya da tıklayınca ada bu bardan yaylanarak büyür; gizlenirken bara küçülüp yüzey
  kalkar. Adanın üstündeki ince şerit de adaya sayılır (imleç tepede kalınca aç-kapa döngüsü olmasın).
- **Büyütülmüş pencere:** boştaki ada çekilir (pencere başlığının üstüne biniyordu), tutamaç görünür. Müzik,
  zamanlayıcı ve olaylar görünür.
- **Tam ekran tarayıcı, medya çalmıyorken:** ada gizli, tutamaç görünür.
- **Başka her tam ekran** (film, oynatıcı, oyun; medya çalan tarayıcı): tutamaç yok, ada kendiliğinden hiç
  gelmez. Yalnız ses, parlaklık, mikrofon, klavye düzeni gibi Plasma göstergeleri ve müzik başlangıcı / parça
  değişimi kısa süre iner. Bildirim (geçmişe yine yazılır), pano, cihaz ve zamanlayıcı inmez.
- **Neden tarayıcı listesi:** "oyunu tanımak" yerine kural tersine çevrildi; tutamaç yalnız bilinen tarayıcılarda
  (uygulama kimliği) ve o tarayıcı MPRIS'te medya çalmıyorken çıkar. Oyun tanıma kaçırsa bile tutamaç gelmez.
  Oyun tanıma (Steam, Wine/Proton, gamescope, Lutris, Heroic, `GameApps`) yine `Screen::Game` olarak kalır.
- "Ekranı kaplayan pencerede" ayarı: `never` hiçbir şey göstermez (göstergeler de), `show` hep gösterir.

## 6. Hava durumu (karar 2026-12-18)

- `ro-pulse-weather`: raporu Open-Meteo'dan alan (Qt Network) küçük bir C++ programı. ro-weather ile aynı ayarı
  okur (`~/.config/rorc` → `[Weather] source`, örnek `openmeteo|41.0138|28.9497|İstanbul`), sonucu JSON olarak
  yazıp kapanır. 0.1.8'e kadar KDE'nin hava motoru (BBC) kullanılıyordu; ro-weather Open-Meteo'ya geçince ortak
  konum tanınmaz oldu, Pulse da geçti (2026-12-22).
- Pulse onu **yalnız hava sayfası açılınca ve önbellek 30 dakikadan eskiyse** çalıştırır. Süreç 1-2 saniye
  yaşar; bellekte sürekli yer tutmaz. Önbellek `~/.cache/ro-pulse/weather.json`; konumu ve birimi de tutar.
  `rorc` her açılışta okunur, konum ya da birim değiştiyse önbellek kullanılmaz (Hava Durumu ayar sayfası
  Pulse'a haber vermez).
- Sağlayıcı, konum ve birim ro-weather ile aynıdır; API anahtarı yok. Rapor isteğinde yalnız koordinat gider.
  Kaynak gösterme metni: Open-Meteo.com (CC BY 4.0).

## 7. Sonraki aşama (karar ölçümden sonra)

Pulse devam ederse:

- **Bildirim balonları:** Ro-KDE-Plasma-Workspace'teki `org.ro.notifications`'a "Pulse çalışırken balon
  gösterme" yaması. Geçmiş ve rahatsız etme orada kalır.
- **Plasma göstergeleri:** dağıtım varsayılanıyla kapatılır (`ro-asd-defaults`, `/etc/xdg/plasmarc`).
- **Control Center:** taşınan bölümler Ro sistem tepsisi çatalından (Ro-KDE-Plasma-Workspace) çıkarılır.
- **Ro-Theme istisnası:** adanın kendi görünümü ve hareketi WGT-03, WGT-10 ve 00 §3.7'den ayrılır; yazılı
  istisna gerekir.

### Kontrol Merkezi ile yerleşim (karar 2026-12-19)

Bildirimler, müzik, pano ve ses/parlaklık göstergesi için kullanıcı "yalnız Pulse / yalnız Kontrol Merkezi /
ikisi" seçer (Sistem Ayarları › Görünüş ve Stil › Pulse). Pulse kapalıysa ya da çalışmıyorsa her şey Kontrol
Merkezi'nde durur. Kontrol Merkezi (ro-widgets) ve bildirim balonları (Ro-KDE-Plasma-Workspace) seçimi D-Bus'tan
(`org.ro.Pulse.Placement`) okur; ad sahipsizse Pulse yok sayılır. Plasma'nın göstergesini Pulse `plasmarc` ile
kapatır, kapanınca geri açar. Ayrıntı: `docs/PLACEMENT.md`. Bu karar §1'deki "Control Center'dan hiçbir şey
kaldırılmaz" ve "çift gösterim bilerek kabul edilir" maddelerinin yerine geçer.

### Kilit ekranında ada (karar 2026-12-19)

Kilitliyken KWin yalnız kilit ekranını çizer; Pulse'un yüzeyini oraya çıkarmak güvenlik açığı olur. Bu yüzden
Pulse durumunu `org.ro.Pulse` üzerinde yayımlar (özellikler, `Snapshot()`, `StateChanged`), Ro kilit ekranı
adayı QML ile kendisi çizer (Ro-KDE-Plasma-Login). Bildirim başlığı ve metni, pano ve hava hiç yayımlanmaz.
Ayrıntı: `docs/STATE.md`.

## 8. Ölçüm yöntemi

- Bellek: `/proc/<pid>/smaps_rollup` → RSS, PSS ve özel (USS = `Private_Clean + Private_Dirty`). Ana ölçüt
  **PSS**: paylaşılan kitaplıkları paylaşanlar arasında böler.
- CPU: `/proc/<pid>/stat` ile boştayken 10 dakikalık CPU zamanı; uyanmalar için `powertop`.
- Her ölçüm: boşta (10 sn sonra), bir açılıp kapanmadan sonra, müzik çalarken. GPU ve CPU çizici ayrı ayrı.
- Sonuçlar `docs/MEASUREMENTS.md`'ye makine, tarih ve Rune sürümüyle yazılır.
