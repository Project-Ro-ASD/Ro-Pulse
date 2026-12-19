// SPDX-License-Identifier: GPL-3.0-or-later
//! Plasma'nın ekran göstergesi (OSD): ses/parlaklık göstergesi yalnız Pulse'taysa Plasma'nınki kapatılır.
//!
//! plasmashell `plasmarc` → `[OSD] Enabled` anahtarını her gösterimde okur. Değişikliği dosyayı izleyerek değil
//! KConfig bildirimiyle (`KConfigWatcher`, plasma-workspace 6.8 shell/osd.cpp) alır: bu yüzden `--notify` ile
//! yazılır. Yeniden başlatma gerekmez. Gösterge çağrıları (`org.kde.osdService`) yine gelir, Pulse onları izlemeye devam eder.
//!
//! Kapatmayı Pulse yaptıysa yanına `RoPulseOwned=true` yazar; geri açarken yalnız kendi yazdığını siler.
//! Kullanıcı göstergeyi zaten kapatmışsa dokunulmaz. Pulse çökerse `ro-pulse.service` →
//! `ExecStopPost=ro-pulse --restore-plasma` geri açar. Sözleşme: `docs/PLACEMENT.md`.

use std::process::Command;

use pulse_core::Place;

use crate::log;

const FILE: &str = "plasmarc";
const GROUP: &str = "OSD";
const OWNED: &str = "RoPulseOwned";

fn read(key: &str, default: &str) -> String {
    Command::new("kreadconfig6")
        .args(["--file", FILE, "--group", GROUP, "--key", key, "--default", default])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_ascii_lowercase())
        .unwrap_or_else(|| default.to_owned())
}

fn write(key: &str, value: Option<&str>) -> bool {
    let mut cmd = Command::new("kwriteconfig6");
    cmd.args(["--file", FILE, "--group", GROUP, "--key", key, "--notify"]);
    match value {
        Some(v) => cmd.arg(v),
        None => cmd.arg("--delete"),
    };
    match cmd.status() {
        Ok(s) if s.success() => true,
        Ok(s) => {
            log("plasma-osd", format!("kwriteconfig6 {key}: {s}"));
            false
        }
        Err(e) => {
            log("plasma-osd", format!("kwriteconfig6 çalıştırılamadı: {e}"));
            false
        }
    }
}

/// Gösterge yerleşimine göre Plasma'nın göstergesini kapatır ya da geri açar.
pub fn apply(place: Place) {
    if place == Place::Pulse {
        take();
    } else {
        release();
    }
}

fn take() {
    if read(OWNED, "false") == "true" {
        return;
    }
    if read("Enabled", "true") == "false" {
        // Kullanıcı ya da dağıtım zaten kapatmış: sahiplenme.
        return;
    }
    // Önce sahiplik: arada çökerse geri açma yine çalışır.
    if write(OWNED, Some("true")) {
        write("Enabled", Some("false"));
    }
}

/// Pulse'un kapattığı Plasma göstergesini geri açar; Pulse kapatmadıysa bir şey yapmaz.
pub fn release() {
    if read(OWNED, "false") != "true" {
        return;
    }
    write("Enabled", None);
    write(OWNED, None);
}
