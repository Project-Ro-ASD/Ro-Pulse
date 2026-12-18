# Ro Pulse

Ekranın üst ortasında duran canlı ada. Çalan müziği, ses ve parlaklık değişimlerini, bildirimleri, panoyu,
hava durumunu, zamanlayıcıyı ve Bluetooth cihazlarını tek bir küçük yüzeyde gösterir. Olay gelince genişler,
iş bitince küçülür.

Ro-ASD (Fedora 44 KDE Plasma 6, Wayland) için yazılır. Bağımsız bir süreç olarak çalışır; Plasma kabuğuna
gömülmez.

> Durum: **erken geliştirme.** Bu depodaki ilk hedef, Pulse'u Plasma'nın kendi parçalarına dokunmadan
> bağımsız çalıştırıp bir VM'de kullanışlılığını ve kaynak tüketimini ölçmek. Karar bu ölçüme göre verilecek.

## İçerik

| Yol | Ne |
|---|---|
| `crates/` | Rust kaynakları (Cargo çalışma alanı) |
| `docs/ARCHITECTURE.md` | Mimari, bileşenler ve kararlar |
| `docs/MEASUREMENTS.md` | Bellek ve CPU ölçümleri |
| `prototype/` | Tasarım taslakları (HTML). `ro-pulse-v3.html` güncel görünüm |

## Derleme

```sh
cargo build --release
```

Gerekenler: Rust 1.99 ya da üstü (Fedora 44'te `rust`, `cargo`), çalışma anında `libxkbcommon` ve
`wayland-client`, GPU çizimi için Vulkan sürücüsü (yoksa CPU çizimine düşer).

## Lisans

GPL-3.0-or-later. Arayüz çatısı [Rune](https://github.com/anomalyco/rune) MIT lisanslıdır.
