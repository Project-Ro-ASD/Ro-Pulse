# Ro Pulse

Ekranın üst ortasında duran, sürüklenerek üst ya da alt kenarda istenen yere taşınabilen canlı ada. Çalan müziği, ses ve parlaklık değişimlerini, bildirimleri, panoyu,
hava durumunu, zamanlayıcıyı ve Bluetooth cihazlarını tek bir küçük yüzeyde gösterir. Olay gelince genişler,
iş bitince küçülür.

Ro-ASD (Fedora 44 KDE Plasma 6, Wayland) için yazılır. Bağımsız bir süreç olarak çalışır; Plasma kabuğuna
gömülmez.

> Durum: **erken geliştirme.** Bu depodaki ilk hedef, Pulse'u Plasma'nın kendi parçalarına dokunmadan
> bağımsız çalıştırıp bir VM'de kullanışlılığını ve kaynak tüketimini ölçmek. Karar bu ölçüme göre verilecek.

## İçerik

| Yol | Ne |
|---|---|
| `crates/pulse-core` | Durum makinesi, görünürlük kuralları, ayarlar (`ro-pulserc`) |
| `crates/pulse-sources` | KDE veri kaynakları: MPRIS, Plasma göstergeleri, bildirimler, Klipper, BlueZ, pencere durumu, hava |
| `crates/pulse-ui` | Ada (Rune), `ro-pulse` ikilisi |
| `helpers/weather` | `ro-pulse-weather`: Open-Meteo hava raporu ve yer araması, JSON |
| `kcm/` | Sistem Ayarları › Görünüş ve Stil › Ro Pulse |
| `data/`, `kwin/` | systemd kullanıcı birimi, `.desktop`, yedek KWin betiği |
| `packaging/`, `tools/` | RPM spec, `tools/build-rpm`, `tools/project-ci`, `tools/measure.sh` |
| `docs/` | Mimari, ayarlar, ölçümler |
| `prototype/` | Tasarım taslakları (HTML). `ro-pulse-v3.html` güncel görünüm |

## Derleme

```sh
cargo build --release                      # yalnız ada
cargo run -p pulse-ui --release -- --demo  # KDE olmadan örnek olaylarla
tools/build-rpm 0.1.10 x86_64 out/          # Fedora 44 RPM (gerekirse podman konteynerinde)
```

## Deneme (VM)

```sh
sudo dnf install ./ro-pulse-0.1.10-1.fc44.x86_64.rpm
systemctl --user start ro-pulse            # sonraki oturumlarda kendiliğinden başlar
busctl --user call org.ro.Pulse /org/ro/Pulse org.ro.Pulse OpenPage s music
tools/measure.sh $(pgrep -x ro-pulse) 10   # bellek ve CPU
```

Gerekenler: Rust 1.99 ya da üstü (Fedora 44'te `rust`, `cargo`), çalışma anında `libxkbcommon` ve
`wayland-client`, GPU çizimi için Vulkan sürücüsü (yoksa CPU çizimine düşer).

nouveau (NVK) sürücüsünde harfler GPU yerine CPU'da çizilir, çünkü bu sürücüde parçalı çıktıkları görüldü.
`RO_PULSE_TEXT=cpu` ya da `RO_PULSE_TEXT=gpu` bunu elle seçer.

## Lisans

GPL-3.0-or-later. Arayüz çatısı [Rune](https://github.com/anomalyco/rune) MIT lisanslıdır.
