// SPDX-License-Identifier: GPL-3.0-or-later
//! KConfig biçimindeki `*rc` dosyaları için küçük bir okuyucu.
//!
//! Desteklenen: `[Grup]` başlıkları, `[Grup][Alt]` iç içe gruplar (tek ad olarak `Grup/Alt`), `anahtar=değer`,
//! `#` ve `;` yorumları, `anahtar[$e]` gibi bayraklar (bayrak atılır), `\n`, `\t`, `\\`, `\s` kaçışları.
//! Yerelleştirilmiş anahtarlar (`Ad[tr]`) okunmaz.

use std::collections::BTreeMap;

/// Grup adı → (anahtar → değer).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ini {
    groups: BTreeMap<String, BTreeMap<String, String>>,
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut ini = Ini::default();
        let mut group = String::from("<default>");
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') {
                // "[A][B]" → "A/B"; "[$i]" gibi bayrak grupları yok sayılır.
                let names: Vec<&str> = line
                    .split(']')
                    .filter_map(|p| p.trim().strip_prefix('['))
                    .filter(|n| !n.starts_with('$'))
                    .collect();
                if !names.is_empty() {
                    group = names.join("/");
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let key = key.trim();
            // "Anahtar[$e]" → bayrağı at; "Ad[tr]" gibi yerelleştirmeyi atla.
            let key = match key.find('[') {
                Some(i) if key[i..].starts_with("[$") => &key[..i],
                Some(_) => continue,
                None => key,
            };
            ini.groups.entry(group.clone()).or_default().insert(key.to_owned(), unescape(value.trim()));
        }
        ini
    }

    /// `other`'daki değerler bunlarınkinin üstüne yazılır (sistem → kullanıcı sırası).
    pub fn merge(&mut self, other: Ini) {
        for (g, kv) in other.groups {
            self.groups.entry(g).or_default().extend(kv);
        }
    }

    pub fn get(&self, group: &str, key: &str) -> Option<&str> {
        self.groups.get(group)?.get(key).map(String::as_str)
    }

    pub fn bool(&self, group: &str, key: &str) -> Option<bool> {
        match self.get(group, key)?.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        }
    }

    pub fn set(&mut self, group: &str, key: &str, value: impl Into<String>) {
        self.groups.entry(group.to_owned()).or_default().insert(key.to_owned(), value.into());
    }

    /// KConfig biçiminde yazar (gruplar ve anahtarlar sıralı).
    pub fn to_string(&self) -> String {
        let mut out = String::new();
        for (g, kv) in &self.groups {
            if kv.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push('[');
            out.push_str(&g.replace('/', "]["));
            out.push_str("]\n");
            for (k, v) in kv {
                out.push_str(k);
                out.push('=');
                out.push_str(&escape(v));
                out.push('\n');
            }
        }
        out
    }
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('s') => out.push(' '),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for (i, c) in v.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            ' ' if i == 0 => out.push_str("\\s"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn okur_gruplari_bayraklari_ve_kacislari() {
        let ini = Ini::parse(
            "# yorum\n[General]\nSurface=black\nArt[$e]=blur\nName[tr]=Ada\n\n[Weather]\nsource=bbcukmet|weather|Ankara, Turkey, TR|323786\n[A][B]\nk=\\sbaşta boşluk\\nsatır\n",
        );
        assert_eq!(ini.get("General", "Surface"), Some("black"));
        assert_eq!(ini.get("General", "Art"), Some("blur"));
        assert_eq!(ini.get("General", "Name"), None);
        assert_eq!(ini.get("Weather", "source"), Some("bbcukmet|weather|Ankara, Turkey, TR|323786"));
        assert_eq!(ini.get("A/B", "k"), Some(" başta boşluk\nsatır"));
    }

    #[test]
    fn kullanici_dosyasi_sistemin_ustune_yazar() {
        let mut sys = Ini::parse("[General]\nSurface=black\nSize=m\n");
        sys.merge(Ini::parse("[General]\nSize=l\n"));
        assert_eq!(sys.get("General", "Surface"), Some("black"));
        assert_eq!(sys.get("General", "Size"), Some("l"));
    }

    #[test]
    fn yazip_geri_okur() {
        let mut ini = Ini::default();
        ini.set("General", "Surface", "glass");
        ini.set("A/B", "k", " x\ny");
        assert_eq!(Ini::parse(&ini.to_string()), ini);
    }
}
