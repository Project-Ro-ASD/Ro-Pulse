// SPDX-License-Identifier: GPL-3.0-or-later
//! Tek bir uyandırıcı: bir sonraki son tarihe kadar uyur, sonra adaya `tick` gönderir.
//!
//! Yoklama yok: son tarih yoksa iş parçacığı süresiz bekler (sıfır uyanma).

use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use rune::OverlayHandle;

use crate::ui::Ui;

#[derive(Clone)]
pub struct Sched {
    inner: Arc<(Mutex<Option<Instant>>, Condvar)>,
}

impl Sched {
    pub fn start(handle: OverlayHandle<Ui>) -> Self {
        let inner = Arc::new((Mutex::new(None::<Instant>), Condvar::new()));
        let th = inner.clone();
        std::thread::Builder::new()
            .name("pulse-sched".into())
            .spawn(move || {
                let (lock, cv) = &*th;
                let mut at = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    match *at {
                        None => at = cv.wait(at).unwrap_or_else(|e| e.into_inner()),
                        Some(t) => {
                            let now = Instant::now();
                            if t <= now {
                                *at = None;
                                drop(at);
                                handle.update(|s, _| s.tick());
                                at = lock.lock().unwrap_or_else(|e| e.into_inner());
                            } else {
                                at = cv.wait_timeout(at, t - now).unwrap_or_else(|e| e.into_inner()).0;
                            }
                        }
                    }
                }
            })
            .expect("pulse-sched iş parçacığı");
        Sched { inner }
    }

    pub fn set(&self, at: Option<Instant>) {
        let (lock, cv) = &*self.inner;
        let mut cur = lock.lock().unwrap_or_else(|e| e.into_inner());
        if *cur != at {
            *cur = at;
            cv.notify_one();
        }
    }
}
