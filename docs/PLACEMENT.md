# Pulse ile Kontrol Merkezi arasında yerleşim sözleşmesi

Karar 2026-12-19. Bildirimler, müzik, pano ve ses/parlaklık göstergesi ya Pulse'ta ya Kontrol Merkezi'nde
(ve Plasma'nın kendi balon/gösterge pencerelerinde) ya da ikisinde birden görünür. Kullanıcı her biri için ayrı
seçer. Pulse kapalıysa ya da çalışmıyorsa her şey Kontrol Merkezi'nde, Pulse yokmuş gibi durur.

Bu belge üç depo arasındaki sözleşmedir:

| Depo | Parça | Ne yapar |
|---|---|---|
| Ro-Pulse (bu depo) | `ro-pulse`, ayar sayfası | Seçimi saklar, D-Bus'ta yayımlar, Pulse tarafını gösterir/gizler, Plasma göstergesini devralır |
| ro-widgets | `org.ro.controlcenter` | Müzik kartı, Pano sayfası ve Bildirimler sayfasını seçime göre gizler/gösterir |
| Ro-KDE-Plasma-Workspace | `org.ro.notifications` | Bildirim balonlarını seçime göre gizler/gösterir |

## Özellikler ve değerler

| Anahtar | Pulse tarafı | Sistem tarafı |
|---|---|---|
| `notifications` | Ada bildirim kartı ve bildirim sayfası | Plasma bildirim balonları (`org.ro.notifications`) ve Kontrol Merkezi › Bildirimler |
| `music` | Ada müzik görünümü ve sayfası | Kontrol Merkezi müzik kartı (`MediaCard`) |
| `clipboard` | Ada pano bildirimi ve sayfası | Kontrol Merkezi › Pano sayfası ve tepsi öğesi |
| `osd` | Ada ses/parlaklık/mikrofon/klavye düzeni göstergesi | Plasma'nın ekran göstergesi (OSD) |

Değerler:

- `pulse`: yalnız Pulse'ta. Sistem tarafı o parçayı gizler.
- `system`: yalnız Kontrol Merkezi / Plasma'da. Pulse o parçayı göstermez.
- `both`: ikisinde de.

Varsayılan: hepsi `pulse`.

Hava durumu bu sözleşmenin dışındadır: Kontrol Merkezi'nde yok, paneldeki Ro Hava widget'ına dokunulmaz.
Wi-Fi, Bluetooth, ses kaydırıcısı ve hızlı ayarlar Kontrol Merkezi'nde kalır.

## Doğruluk kaynağı: D-Bus

Sistem tarafı yapılandırma dosyasını değil D-Bus'ı okur. Böylece Pulse kapalıyken, çökmüşken ya da hiç
kurulu değilken davranış kendiliğinden doğru olur.

- Oturum veri yolu, ad `org.ro.Pulse`, yol `/org/ro/Pulse`, arayüz `org.ro.Pulse`.
- **Ad sahipsizse** (Pulse kurulu değil, kapalı, çökmüş): sistem tarafı her şeyi gösterir.
- **Ad sahipliyse:** `Placement() → a{ss}` çağrılır, ör. `{"notifications": "pulse", "music": "both",
  "clipboard": "pulse", "osd": "pulse"}`. Değer `pulse` olan parçayı sistem tarafı gizler; `system` ya da
  `both` olanı gösterir. Bilinmeyen anahtar ya da değer `both` sayılır.
- Seçim değişince Pulse `PlacementChanged(a{ss})` sinyalini yayar (aynı sözlük).
- Ad sahipliği değişimi (`org.freedesktop.DBus.NameOwnerChanged`, QML'de `DBusServiceWatcher` ya da
  eşdeğeri) Pulse'un açılıp kapandığını bildirir.

QML'de sinyale abone olmak zorsa şu da yeterli: ad sahipliği değişince ve Kontrol Merkezi açılırken
`Placement()` yeniden çağrılır; bildirim balonu tarafında son okunan değer kullanılır ve sinyal ya da sahiplik
değişiminde tazelenir.

Elle deneme:

```sh
busctl --user call org.ro.Pulse /org/ro/Pulse org.ro.Pulse Placement
dbus-monitor "type='signal',interface='org.ro.Pulse',member='PlacementChanged'"
```

## Saklama (yalnız Pulse ve ayar sayfası okur/yazar)

`~/.config/ro-pulserc`:

```ini
[Placement]
Notifications=pulse
Music=pulse
Clipboard=pulse
Osd=pulse
```

Eski `[Modules] Music/Notifications/Clipboard/Osd=false` değerleri `system` olarak okunur.

## Plasma ekran göstergesi (OSD)

`osd=pulse` iken Pulse, Plasma'nın göstergesini `plasmarc` → `[OSD] Enabled=false` ile kapatır (plasmashell bu
dosyayı izler, yeniden başlatma gerekmez). Kapatmayı Pulse yaptıysa Pulse kapanınca ya da çökünce geri açılır
(`ro-pulse.service` → `ExecStopPost`). Kullanıcı göstergeyi zaten kendisi kapatmışsa Pulse dokunmaz.
