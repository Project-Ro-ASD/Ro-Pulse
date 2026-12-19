// SPDX-License-Identifier: GPL-3.0-or-later
//! Sistem teması: vurgu rengi ya da renk şeması değişince arayüze haber verir.
//!
//! KDE ayarları `KConfig::Notify` ile yazınca `/kdeglobals` yolunda `org.kde.kconfig.notify.ConfigChanged`
//! yayılır (vurgu rengi, duvar kâğıdından vurgu). Renk şeması uygulanınca ayrıca
//! `/KGlobalSettings` `org.kde.KGlobalSettings.notifyChange` gelir. İkisi de yeniden okumaya yeter.

use futures_lite::StreamExt;
use zbus::message::Type;
use zbus::{MatchRule, MessageStream};

use crate::{Msg, Sink, log};

pub async fn run(conn: zbus::Connection, sink: Sink) {
    if let Err(e) = watch(&conn, &sink).await {
        log("tema", format!("vurgu rengi izlenemiyor: {e}"));
    }
}

async fn watch(conn: &zbus::Connection, sink: &Sink) -> zbus::Result<()> {
    let kconfig = MatchRule::builder()
        .msg_type(Type::Signal)
        .path("/kdeglobals")?
        .interface("org.kde.kconfig.notify")?
        .member("ConfigChanged")?
        .build();
    let global = MatchRule::builder()
        .msg_type(Type::Signal)
        .path("/KGlobalSettings")?
        .interface("org.kde.KGlobalSettings")?
        .member("notifyChange")?
        .build();
    let a = MessageStream::for_match_rule(kconfig, conn, Some(8)).await?;
    let b = MessageStream::for_match_rule(global, conn, Some(8)).await?;
    let mut both = a.race(b);
    while let Some(msg) = both.next().await {
        if msg.is_ok() {
            sink(Msg::Theme);
        }
    }
    Ok(())
}
