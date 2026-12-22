//! Arayüz metinleri. Kaynak dil İngilizce; oturum Türkçeyse Türkçesi gösterilir.
//! Yeni metin: çağrıda `tr("English")`, karşılığı aşağıdaki tabloda.

use std::sync::OnceLock;

/// Metnin oturum dilindeki karşılığı.
pub fn tr(en: &'static str) -> &'static str {
    static TURKISH: OnceLock<bool> = OnceLock::new();
    if *TURKISH.get_or_init(|| is_turkish(|k| std::env::var(k).ok())) {
        turkish(en).unwrap_or(en)
    } else {
        en
    }
}

/// gettext sırası: LC_ALL, LC_MESSAGES, LANG yereli verir; C dışında LANGUAGE listesi öne geçer.
fn is_turkish(var: impl Fn(&str) -> Option<String>) -> bool {
    let set = |k: &str| var(k).filter(|v| !v.is_empty());
    let Some(locale) = set("LC_ALL")
        .or_else(|| set("LC_MESSAGES"))
        .or_else(|| set("LANG"))
    else {
        return false;
    };
    if locale == "C" || locale == "POSIX" || locale.starts_with("C.") {
        return false;
    }
    let first = set("LANGUAGE")
        .and_then(|l| l.split(':').find(|p| !p.is_empty()).map(str::to_owned))
        .unwrap_or(locale);
    first.split(['_', '.', '@']).next() == Some("tr")
}

pub fn turkish(en: &str) -> Option<&'static str> {
    Some(match en {
        "Nothing playing" => "Çalan bir şey yok",
        "Microphone off" => "Mikrofon kapalı",
        "Microphone on" => "Mikrofon açık",
        "Copied" => "Kopyalandı",
        "now" => "şimdi",
        "Close" => "Kapat",
        "Track position" => "Parçadaki konum",
        "Notifications" => "Bildirimler",
        "Do not disturb" => "Rahatsız etme",
        "Clear" => "Temizle",
        "No notifications" => "Bildirim yok",
        "Remove" => "Kaldır",
        "Loading the weather…" => "Hava durumu yükleniyor…",
        "Clipboard" => "Pano",
        "Clipboard is empty" => "Pano boş",
        "Copied again" => "Alındı",
        "Pin" => "Sabitle",
        "Pause" => "Duraklat",
        "Resume" => "Sürdür",
        "Cancel" => "İptal",
        "Time is up" => "Süre doldu",
        "Bluetooth device" => "Bluetooth cihazı",
        "on" => "açık",
        "off" => "kapalı",
        "Touchpad" => "Dokunmatik yüzey",
        "Mobile data" => "Mobil veri",
        "Power saver" => "Güç tasarrufu",
        "Balanced" => "Dengeli",
        "Performance" => "Performans",
        "No location chosen. Choose one in System Settings › Appearance & Style › Pulse." => {
            "Konum seçilmedi. Sistem Ayarları › Görünüş ve Stil › Ro Pulse'tan seçin."
        }
        "Could not get the weather. Check the network connection." => {
            "Hava durumu alınamadı. Ağ bağlantısını denetleyin."
        }
        "min" => "dk",
        "h" => "sa",
        "d" => "gün",
        "Unknown length" => "Süre bilinmiyor",
        "The {} timer has finished." => "{} zamanlayıcı bitti.",
        "minute" => "dakikalık",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_order() {
        let of = |vars: &[(&str, &str)]| {
            is_turkish(|k| {
                vars.iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| (*v).to_owned())
            })
        };
        assert!(of(&[("LANG", "tr_TR.UTF-8")]));
        assert!(!of(&[("LANG", "en_US.UTF-8")]));
        assert!(!of(&[]));
        assert!(of(&[
            ("LANG", "en_US.UTF-8"),
            ("LC_MESSAGES", "tr_TR.UTF-8")
        ]));
        assert!(of(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "tr:en_US")]));
        assert!(!of(&[("LANG", "tr_TR.UTF-8"), ("LANGUAGE", "de")]));
        assert!(!of(&[("LC_ALL", "C.UTF-8"), ("LANGUAGE", "tr")]));
        // Türkçe olmayan, "tr" ile başlayan diller
        assert!(!of(&[("LANG", "trv_TW.UTF-8")]));
    }

    /// Kaynaktaki her `tr("…")` metninin Türkçesi var, tabloda kullanılmayan metin yok.
    #[test]
    fn every_text_is_translated() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let mut used = std::collections::BTreeSet::new();
        for dir in ["pulse-core", "pulse-sources", "pulse-ui"] {
            for file in std::fs::read_dir(crates.join(dir).join("src")).unwrap() {
                let path = file.unwrap().path();
                if path.ends_with("tr.rs") || path.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let source = std::fs::read_to_string(&path).unwrap();
                for (i, _) in source.match_indices("tr(\"") {
                    if source[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let text = source[i + 4..].split('"').next().unwrap();
                    assert!(
                        turkish(text).is_some(),
                        "{}: \"{text}\" çevrilmemiş",
                        path.display()
                    );
                    used.insert(text.to_owned());
                }
            }
        }
        let table = include_str!("tr.rs")
            .split("Some(match en {")
            .nth(1)
            .unwrap()
            .split("_ => return None")
            .next()
            .unwrap();
        for line in table.lines().filter(|l| l.contains("=>")) {
            let text = line.split('"').nth(1).unwrap();
            assert!(used.contains(text), "tabloda kullanılmayan metin: {text}");
        }
    }
}
