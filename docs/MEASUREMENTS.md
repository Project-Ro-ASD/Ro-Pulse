# Ölçümler

Yöntem: `docs/ARCHITECTURE.md` §8. Araç: `tools/measure.sh <pid> <sn>`.

- **PSS:** paylaşılan kitaplıkları paylaşanlar arasında bölünmüş bellek. Ana ölçüt.
- **Kirli özel:** yalnız bu sürecin, geri alınamayan belleği (yığın, GPU tamponları).
- **Temiz özel:** çoğunlukla programın ve sürücünün kodu; diskten okunur, bellek sıkışınca atılabilir.
- **CPU:** 10 saniyede harcanan süre, tek çekirdeğe göre yüzde. "demo" her 2 saniyede bir durum değiştirir
  (boşta → müzik → açık → müzik): sürekli animasyon, gerçek kullanımdan çok daha yoğun.

## 2026-12-18 · Bellek denemesi (spike), geliştirme makinesi

- Makine: Ryzen 9 8945HS, RTX 4060 Laptop (dGPU modu, ekran NVIDIA'da; Radeon 780M Vulkan'a görünüyor
  ama ekran sürmüyor), 14 GiB. Fedora 45, Hyprland (KDE değil).
- Rune `7fca48d6`. Ada: boşta hap, müzik kompakt, açık müzik görünümü (statik içerik, gerçek veri yok).
- Overlay yüzeyi 420 × 240 pt, `wlr-layer-shell`, yalnız ada tıklama alır.

### Yalın derleme (`lean`, ikili 28 MB)

| Çizim | Durum | RSS | PSS | Kirli özel | CPU |
|---|---|---|---|---|---|
| GPU, tüm Vulkan sürücüleri yoklanır (varsayılan) | boşta | 106 | 95 | 40 | %0,1 |
| GPU, tüm sürücüler | demo | 118 | 105 | 29 | %7,2 |
| GPU, yalnız NVIDIA sürücüsü | boşta | 106 | 96 | 22 | %0 |
| GPU, yalnız NVIDIA | demo | 117 | 105 | 30 | %7,5 |
| CPU çizici (yüzey yine NVIDIA'da) | boşta | 107 | 96 | 24 | %0 |
| CPU çizici | demo | 107 | 96 | 25 | %0 |
| llvmpipe (yazılımsal Vulkan) | boşta | 121 | 94 | 33 | %0 |
| llvmpipe | demo | 141 | 112 | 44 | %25 |

MiB cinsinden.

### Varsayılan Rune derlemesi (ikili 35 MB), karşılaştırma

| Çizim | Durum | RSS | PSS | CPU |
|---|---|---|---|---|
| GPU, tüm sürücüler | demo | 178 | 173 | %7,2 |
| GPU, yalnız NVIDIA | demo | 115 | 107 | %6,7 |
| CPU çizici (NVIDIA yüklü) | boşta | 105 | 100 | %0 |

### Bulgular

1. **Boşta CPU sıfır.** Animasyon yokken kare üretilmiyor; hedef tutuyor.
2. **Belleği GPU sürücüsü belirliyor, Rune değil.** Kirli özel bellek 22-25 MiB; geri kalan büyük kısmı
   NVIDIA sürücüsünün kodu. Plasma oturumunda KWin ve plasmashell de aynı sürücüyü yüklediği için PSS bu
   tablodakinden düşük çıkacaktır.
3. **Tüm Vulkan sürücülerini yoklamak pahalı:** varsayılan derlemede +66 MiB. Pulse, yalnız ekranı süren
   GPU'nun sürücüsünü yüklemeli (Vulkan yükleyicisinde `VK_LOADER_DRIVERS_SELECT`).
4. **Yalın derleme** ikiliyi 35 → 28 MB küçültüyor; sistem yazı tipiyle çizim doğru.
5. **CPU çizici GPU sürücüsünden kurtarmıyor:** Rune, Linux'ta overlay için yine GPU yüzeyi açıyor. Vulkan
   sürücüsü hiç yokken overlay açılamıyor ("could not create its GPU surface"); o durumda süreç 26 MiB RSS'e
   iniyor ama ada görünmüyor. Overlay'in GPU'suz (`wl_shm`) çizilebilmesi Rune'a istek ya da yerel yama
   gerektirir; olursa hedef ~25-30 MiB.
6. **llvmpipe** (GPU'suz VM'lerde olası yol) çalışıyor ama animasyonda CPU %25 ve 38 iş parçacığı.
7. **Görsel:** Hyprland'de AMD çizip NVIDIA'da birleştirildiğinde yüzey siyah çıkıyor (GPU'lar arası paylaşım).
   NVIDIA ve llvmpipe ile çizim doğru.

### VM'de ölçülecek

- KWin altında aynı tablo (virtio-gpu / venus ya da llvmpipe).
- Plasma'nın NVIDIA/Mesa kitaplıklarını paylaşınca gerçek PSS.
- Saydam alana tıklamanın alttaki pencereye geçmesi.

## 2026-12-18 · Tam arayüz (deneme kipi), geliştirme makinesi

Aynı makine, yalnız NVIDIA sürücüsü (`VK_DRIVER_FILES`), `ro-pulse --demo` (örnek müzik, ses, bildirim,
pano, cihaz olayları).

| Durum | RSS | PSS | Kirli özel | CPU |
|---|---|---|---|---|
| Boşta (bu makinede KDE kaynakları yok) | 115 | 104 | 52 | %0 |
| Müzik çalıyor, kompakt, kararlı | 117 | 106 | 30 | %0 |

MiB cinsinden.

### Görsel değişikliğin bedeli

Ölçüm: müzik kompakt görünümünde yalnız ekolayzır çubuklarının yüksekliği değiştirildi.

| Değişiklik sıklığı | CPU |
|---|---|
| Hiç (görünüm aynı kalıyor, güncelleme saniyede 8) | %1,3 |
| Saniyede 1 | %6,5-10 |
| Saniyede 2 | %17 |
| Saniyede 8 | %14-15 |
| Rune döngü animasyonu (her kare) | %15 |

- Görünüm değişmeyen güncellemeler ucuz (~1,6 ms). **Ekranda bir şey değişince Rune ~65 ms CPU harcıyor**
  (birkaç kare). GPU ya da CPU çizici, gölge ve yay animasyonu bunu değiştirmiyor.
- Sonuç: Pulse'ta sürekli değişen öğe yok.
  - Ekolayzır sabit: çalarken vurgu renginde, duraklatılmışken soluk.
  - Kompakt zamanlayıcı dakikada bir değişiyor, son dakikada saniyede bir.
  - Saniyelik güncelleme yalnız açık sayfalarda (müzik ilerlemesi, zamanlayıcı); bunlar kısa süre açık
    kalıyor.
- Rune'a bildirilecek bir bulgu; VM'de ve KWin altında tekrar ölçülmeli.

## 2026-12-18 · VM (Ro-ASD 44, Plasma 6.8.4, KWin)

- QEMU/KVM, 4 çekirdek, 4 GiB, virtio-vga (3B hızlandırma yok): Rune yazılımsal Vulkan (llvmpipe) ile çiziyor.
- `ro-pulse-0.1.0-1.fc44` RPM'i; systemd kullanıcı birimiyle oturumla başladı.

| Durum | RSS | PSS | Kirli özel | CPU |
|---|---|---|---|---|
| Boşta | 137 | 85 | 42 | %0 |
| Ro Music çalıyor (kapak yüklü), kompakt | 165 | 112 | 66 | %0 |
| Karşılaştırma: plasmashell | – | 469 | 375 | – |

MiB cinsinden.

### Çalışan

- Plasma göstergeleri (ses tuşu), bildirim izleyicisi (kart, büyütülmüş pencerenin üstünde),
  Klipper (servisi bekleme düzeltmesinden sonra), Ro Music ile MPRIS (kapak ve kapaktan zemin), hava sayfası
  ("konum seçilmedi" uyarısı).
- Sistem Ayarları › Görünüş ve Stil altında Ro Pulse sayfası listeleniyor.
- KWin Plasma pencere protokolü izni `.desktop` satırıyla alındı (hata yok).

### Bulunan ve düzeltilen

- Pulse oturumda plasmashell'den önce başlayınca Klipper yoktu; pano kaynağı pes ediyordu → servis bekleniyor.
- Büyütülmüş pencerede ada tamamen kayboluyordu → büyütülmüş pencere sayılmıyor; yalnız tam ekran gizliyor,
  oyunlarda hiç gelmiyor, diğer tam ekranlarda üst kenarda bekletince açılıyor.
- Spec: Sistem Ayarları paketinin adı `plasma-systemsettings`.

### Bu aşamada bilerek kabul edilen

- Plasma'nın kendi ses göstergesi ve bildirim balonu da çıkıyor (çift gösterim).

### 2026-12-19 · Açma/kapatma ve tam ekran (VM)

- "Ro Pulse'u kullan" kapatılınca Pulse `Reload` çağrısında çıkıyor; kapalıyken birim başlatılırsa hemen çıkıyor
  (systemd yeniden başlatmıyor); açılınca `systemctl --user start` ile geliyor. Sayfa Görünüş ve Stil altında,
  anahtar en üstte, Türkçe.
- Tam ekran (KWin'den etkin pencere tam ekran yapıldı): ada gizlendi, üst kenarda bekletince açıldı.
- Büyütülmüş pencerede boştaki ada ortalanmış pencere başlığının üstüne biniyordu → artık çekiliyor; ses
  göstergesi ve üst kenarda bekletince açılma VM'de doğrulandı.
