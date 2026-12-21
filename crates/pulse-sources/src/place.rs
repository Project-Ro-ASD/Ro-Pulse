// SPDX-License-Identifier: GPL-3.0-or-later
//! Adanın yerini `ro-pulserc`'ye yazar. `--notify` ile: açık duran ayar sayfası yeni yeri görür.

use std::process::Command;
use std::sync::Mutex;

use pulse_core::Config;

use crate::log;

/// Yalnız yerle ilgili anahtarlar yazılır, dosyanın kalanına dokunulmaz. Çağıranı bekletmez.
pub fn save(config: &Config) {
    static WRITING: Mutex<()> = Mutex::new(());
    let entries = config.place_entries();
    std::thread::spawn(move || {
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        for (key, value) in entries {
            let status = Command::new("kwriteconfig6")
                .args(["--file", pulse_core::config::FILE, "--group", "General", "--key", key, "--notify", &value])
                .status();
            match status {
                Ok(s) if s.success() => {}
                Ok(s) => log("konum", format!("kwriteconfig6 {key}: {s}")),
                Err(e) => log("konum", format!("kwriteconfig6 çalıştırılamadı: {e}")),
            }
        }
    });
}
