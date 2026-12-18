// SPDX-License-Identifier: GPL-3.0-or-later
// Ro Pulse yedek yolu: etkin pencere ekranı kaplıyor mu (büyütülmüş ya da tam ekran)?
// Asıl yol Plasma pencere protokolü (docs/ARCHITECTURE.md §5); bu betik varsayılan olarak kapalıdır.

const MAXIMIZE_FULL = 3;
let last = null;
let watched = null;

function covered(w) {
    return !!w && !w.minimized && (w.fullScreen || w.maximizeMode === MAXIMIZE_FULL);
}

function report() {
    const now = covered(workspace.activeWindow);
    if (now !== last) {
        last = now;
        callDBus("org.ro.Pulse", "/org/ro/Pulse", "org.ro.Pulse", "SetCovered", now);
    }
}

function watch(w) {
    if (watched) {
        watched.fullScreenChanged.disconnect(report);
        watched.maximizedChanged.disconnect(report);
        watched.minimizedChanged.disconnect(report);
    }
    watched = w;
    if (w) {
        w.fullScreenChanged.connect(report);
        w.maximizedChanged.connect(report);
        w.minimizedChanged.connect(report);
    }
    report();
}

workspace.windowActivated.connect(watch);
watch(workspace.activeWindow);
