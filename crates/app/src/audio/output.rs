//! The sound device going and coming back. mpv follows the system's
//! default device while one is left, but when the last one goes (a USB
//! DAC switched off while the monitor's speakers sleep) it fails to open
//! any, deselects the audio track ("Audio: no audio") and stays silent
//! when a device comes back, until the next file (the owner's log of
//! 2026-11-29: the DAC went, the output moved to the monitor, the monitor
//! went a minute later, and the DAC's return the next day brought no
//! sound back). RVP keeps the track mpv dropped then and selects it
//! again when mpv's device list (`audio-device-list`) names a device.
//!
//! A track that goes for another reason (an on-screen controller's "no
//! audio") is not the device's: a drop counts as the device's loss only
//! within [`NEAR`] of a change of the device list, before or after it,
//! as mpv's failed reopening and the list's change come within
//! milliseconds of each other in either order.

use std::time::{Duration, Instant};

/// How close to a change of the device list a dropped track is the
/// device's loss.
pub const NEAR: Duration = Duration::from_secs(2);

/// What the watch found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// The track went with the last device: the sound comes back with a
    /// device.
    Lost,
    /// A device is listed again: select this track again.
    Back(i64),
}

/// The audio track mpv dropped.
#[derive(Debug, Clone, Copy)]
struct Dropped {
    track: i64,
    at: Instant,
    /// Whether it went with the device (a change of the list came near
    /// it); latched.
    lost: bool,
}

/// Follows mpv's audio track and device list for one file.
#[derive(Debug, Default)]
pub struct Watch {
    /// The audio track that plays (mpv's `aid`), while one does.
    playing: Option<i64>,
    dropped: Option<Dropped>,
    /// When the device list last changed.
    changed: Option<Instant>,
}

impl Watch {
    /// A new file: its own tracks.
    pub fn start_file(&mut self) {
        self.playing = None;
        self.dropped = None;
    }

    /// mpv's audio track changed to `aid` (`None`: none plays) while
    /// `loaded` says whether a file is loaded.
    pub fn track(&mut self, aid: Option<i64>, loaded: bool, now: Instant) -> Option<Output> {
        if let Some(id) = aid.filter(|id| *id > 0) {
            self.playing = Some(id);
            self.dropped = None;
            return None;
        }
        let track = self.playing.take()?;
        if !loaded {
            return None;
        }
        let lost = self
            .changed
            .is_some_and(|changed| now.saturating_duration_since(changed) <= NEAR);
        self.dropped = Some(Dropped {
            track,
            at: now,
            lost,
        });
        lost.then_some(Output::Lost)
    }

    /// mpv's device list changed; `listed` says whether it names a
    /// device.
    pub fn devices(&mut self, listed: bool, now: Instant) -> Option<Output> {
        self.changed = Some(now);
        let dropped = self.dropped.as_mut()?;
        let newly = !dropped.lost && now.saturating_duration_since(dropped.at) <= NEAR;
        dropped.lost |= newly;
        if dropped.lost && listed {
            let track = dropped.track;
            self.dropped = None;
            return Some(Output::Back(track));
        }
        newly.then_some(Output::Lost)
    }
}

/// Whether mpv's `audio-device-list` (its JSON) names a device besides
/// "auto", which it always lists.
#[must_use]
pub fn has_device(list: &str) -> bool {
    match serde_json::from_str::<serde_json::Value>(list) {
        Ok(serde_json::Value::Array(devices)) => devices.iter().any(|device| {
            device
                .get("name")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|name| name != "auto")
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn the_track_comes_back_with_a_device() {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert_eq!(watch.track(Some(2), true, start), None);
        // The last device goes: the list changes, then mpv drops the track.
        assert_eq!(watch.devices(false, at(start, 1000)), None);
        assert_eq!(watch.track(None, true, at(start, 1050)), Some(Output::Lost));
        // More changes with nothing listed keep it lost, hours later too.
        assert_eq!(watch.devices(false, at(start, 1100)), None);
        assert_eq!(watch.devices(false, at(start, 3_600_000)), None);
        assert_eq!(
            watch.devices(true, at(start, 7_200_000)),
            Some(Output::Back(2))
        );
        // Once taken back, nothing is left to give.
        assert_eq!(watch.devices(true, at(start, 7_200_100)), None);
    }

    #[test]
    fn a_drop_before_the_lists_change_is_the_devices_too() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.track(Some(1), true, start);
        assert_eq!(watch.track(None, true, at(start, 5000)), None);
        assert_eq!(watch.devices(false, at(start, 5040)), Some(Output::Lost));
        assert_eq!(
            watch.devices(true, at(start, 60_000)),
            Some(Output::Back(1))
        );
    }

    #[test]
    fn a_device_that_does_not_open_is_tried_at_the_next_change() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.track(Some(3), true, start);
        watch.devices(false, at(start, 1000));
        watch.track(None, true, at(start, 1010));
        assert_eq!(watch.devices(true, at(start, 9000)), Some(Output::Back(3)));
        // mpv took the track but could not open the device.
        assert_eq!(watch.track(Some(3), true, at(start, 9010)), None);
        assert_eq!(watch.track(None, true, at(start, 9020)), Some(Output::Lost));
        assert_eq!(
            watch.devices(true, at(start, 20_000)),
            Some(Output::Back(3))
        );
    }

    #[test]
    fn a_track_dropped_away_from_any_change_stays_off() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.devices(true, start);
        watch.track(Some(1), true, at(start, 10_000));
        // An on-screen controller's "no audio".
        assert_eq!(watch.track(None, true, at(start, 20_000)), None);
        assert_eq!(watch.devices(true, at(start, 30_000)), None);
    }

    #[test]
    fn a_new_file_or_no_file_forgets_the_track() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.track(Some(1), true, start);
        watch.devices(false, at(start, 1000));
        watch.track(None, true, at(start, 1001));
        watch.start_file();
        assert_eq!(watch.devices(true, at(start, 5000)), None);
        // A file that ends takes its track along.
        watch.track(Some(2), true, at(start, 6000));
        assert_eq!(watch.track(None, false, at(start, 6001)), None);
        assert_eq!(watch.devices(true, at(start, 6002)), None);
    }

    #[test]
    fn only_a_named_device_counts() {
        assert!(!has_device(
            r#"[{"name":"auto","description":"Autoselect device"}]"#
        ));
        assert!(has_device(
            r#"[{"name":"auto"},{"name":"wasapi/{21d366cf}","description":"Speakers"}]"#
        ));
        assert!(!has_device(""));
        assert!(!has_device("[]"));
    }
}
