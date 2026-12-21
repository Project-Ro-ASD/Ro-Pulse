// SPDX-License-Identifier: GPL-3.0-or-later
//! Harf maskelerinin nerede çizileceği.
//!
//! Rune, Linux'ta duran yazının harf maskelerini GPU'da tek kanallı (R8) bir dokuya çizer; simgeleri ise CPU'da
//! hazırlayıp aynı dokuya yükler. nouveau'da (Mesa NVK, GTX 1080 Ti) harfler parçalı, simgeler düzgün çıktı. Rune
//! aynı belirti yüzünden Kepler kartlarda NVK'yi zaten kullanmıyor (rune#9835), Maxwell ve sonrası dışarıda.
//! nouveau varken harfler de CPU'da çizilip yüklenir ([`FontSmoothing::Off`]). Diğer sürücülerde bir şey değişmez.

use std::path::Path;

use rune::FontSmoothing;

/// `None`: Rune'un varsayılanı.
pub fn smoothing() -> Option<FontSmoothing> {
    let on_cpu = choose(std::env::var("RO_PULSE_TEXT").ok().as_deref(), || nouveau(Path::new("/sys/class/drm")));
    on_cpu.then_some(FontSmoothing::Off)
}

fn choose(forced: Option<&str>, nouveau: impl FnOnce() -> bool) -> bool {
    match forced {
        Some("cpu") => true,
        Some("gpu") => false,
        _ => nouveau(),
    }
}

/// Ekran kartlarından biri nouveau sürücüsünde mi (`/sys/class/drm/cardN/device/driver`).
fn nouveau(drm: &Path) -> bool {
    let Ok(cards) = std::fs::read_dir(drm) else { return false };
    cards
        .filter_map(Result::ok)
        .filter_map(|c| std::fs::read_link(c.path().join("device/driver")).ok())
        .any(|driver| driver.file_name().is_some_and(|n| n == "nouveau"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nouveau_surucusu_taninir() {
        let dir = std::env::temp_dir().join(format!("ro-pulse-drm-{}", std::process::id()));
        for (card, driver) in [("card0", "amdgpu"), ("card1", "nvidia")] {
            std::fs::create_dir_all(dir.join(card).join("device")).unwrap();
            std::os::unix::fs::symlink(format!("../../drivers/{driver}"), dir.join(card).join("device/driver")).unwrap();
        }
        assert!(!nouveau(&dir));
        std::fs::create_dir_all(dir.join("card2/device")).unwrap();
        std::os::unix::fs::symlink("../../drivers/nouveau", dir.join("card2/device/driver")).unwrap();
        assert!(nouveau(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!nouveau(&dir), "dizin yoksa varsayılan");
    }

    #[test]
    fn ortam_degiskeni_once_gelir() {
        assert!(choose(Some("cpu"), || false));
        assert!(!choose(Some("gpu"), || true));
        assert!(choose(None, || true));
        assert!(!choose(Some("baska"), || false));
    }
}
