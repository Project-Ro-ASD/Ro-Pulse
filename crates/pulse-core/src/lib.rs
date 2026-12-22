// SPDX-License-Identifier: GPL-3.0-or-later
//! Ro Pulse çekirdeği.
//!
//! Veri kaynakları çekirdeğe yalnız [`Event`] gönderir; çekirdek hangi görünümün gösterileceğine karar verir
//! ([`Pulse::view`]); arayüz yalnız çizer. Çekirdek ne D-Bus'ı ne de arayüzü bilir, bu yüzden saatle
//! birlikte ([`std::time::Instant`]) tamamen test edilebilir.

pub mod config;
pub mod dock;
pub mod event;
pub mod ini;
pub mod pulse;
pub mod snapshot;
mod tr;

pub use config::{Accent, Animation, Art, Config, Duration as EventDuration, Edge, Expand, Fullscreen, Idle, Modules, Place, Placement, Position, Shape, Size, Surface};
pub use dock::{Output, Rect, Spot};
pub use event::{Device, DeviceKind, Event, Music, Notification, Playback, Screen, Urgency, Weather, WeatherDay};
pub use pulse::{Page, Pulse, Timer, View};
pub use tr::tr;
pub use snapshot::{MusicState, PopupState, Snapshot, TimerState};
