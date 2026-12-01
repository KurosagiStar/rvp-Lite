//! The sound device going and coming back. mpv follows the system's
//! default device while one is left, but when the last one goes it fails
//! to open any and drops the audio track, and it stays silent when a
//! device comes back, until the next file. The owner's log of 2026-12-01:
//! the USB DAC went and the sound moved to the monitor's HDMI, the
//! monitor's device went five minutes later, and its return a minute after
//! that brought no sound back.
//!
//! mpv drops the track without changing `aid`: the option still names the
//! track, while `current-tracks/audio/id` and `current-ao` go (checked
//! with an output that cannot open, `tests/headless.rs` in rvp-engine). A
//! track turned off by the user or an on-screen controller changes `aid`
//! too, so that one stays off. RVP keeps the dropped track and selects it
//! again once mpv's `audio-device-list` names a device: when the list
//! changes, and every [`RETRY`] while it waits, as no list change from
//! Windows' libmpv was seen yet.

use std::time::{Duration, Instant};

/// How often the device list is read while a track waits for a device.
pub const RETRY: Duration = Duration::from_secs(2);

/// What the watch found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// The track went with the output: the sound comes back with a
    /// device.
    Lost,
    /// A device is listed again: select this track again.
    Back(i64),
}

/// The track mpv dropped, in which file, and when the device list was last
/// read for it.
#[derive(Debug, Clone)]
struct Lost {
    track: i64,
    path: String,
    looked: Instant,
}

/// Follows mpv's audio track, output and device list.
#[derive(Debug, Default)]
pub struct Watch {
    lost: Option<Lost>,
}

/// mpv's audio state as observed.
#[derive(Debug, Clone, Copy)]
pub struct Audio<'a> {
    /// The track that plays (`current-tracks/audio/id`).
    pub playing: Option<i64>,
    /// The track asked for (`aid`; `None` when audio is off).
    pub asked: Option<i64>,
    /// The output (`current-ao`).
    pub output: Option<&'a str>,
    /// The file loaded.
    pub path: Option<&'a str>,
}

impl Watch {
    /// A new file: its own tracks.
    pub fn start_file(&mut self) {
        self.lost = None;
    }

    /// mpv's audio state changed.
    pub fn audio(&mut self, audio: Audio<'_>, now: Instant) -> Option<Output> {
        let asked = audio.asked.filter(|track| *track > 0);
        if audio.playing.is_some() || asked.is_none() {
            // It plays, or the user turned it off.
            self.lost = None;
            return None;
        }
        let (Some(track), None, Some(path)) = (asked, audio.output, audio.path) else {
            return None;
        };
        if self.lost.is_some() {
            return None;
        }
        self.lost = Some(Lost {
            track,
            path: path.to_owned(),
            looked: now,
        });
        Some(Output::Lost)
    }

    /// Whether to read the device list now: a track waits, and the list
    /// was last read [`RETRY`] ago.
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.lost
            .as_ref()
            .is_some_and(|lost| now.saturating_duration_since(lost.looked) >= RETRY)
    }

    /// The device list was read: `listed` says whether it names a device,
    /// `path` is the file loaded now.
    pub fn devices(&mut self, listed: bool, path: Option<&str>, now: Instant) -> Option<Output> {
        let lost = self.lost.as_mut()?;
        lost.looked = now;
        if path != Some(lost.path.as_str()) {
            // Its file is gone.
            self.lost = None;
            return None;
        }
        if !listed {
            return None;
        }
        let track = lost.track;
        self.lost = None;
        Some(Output::Back(track))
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

    const FILE: &str = "/films/one.mkv";

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    fn audio(playing: Option<i64>, asked: Option<i64>, output: Option<&str>) -> Audio<'_> {
        Audio {
            playing,
            asked,
            output,
            path: Some(FILE),
        }
    }

    #[test]
    fn the_track_comes_back_with_a_device() {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert_eq!(
            watch.audio(audio(Some(2), Some(2), Some("wasapi")), start),
            None
        );
        // The output goes first, then the track, while `aid` stays.
        assert_eq!(
            watch.audio(audio(Some(2), Some(2), None), at(start, 10)),
            None
        );
        assert_eq!(
            watch.audio(audio(None, Some(2), None), at(start, 20)),
            Some(Output::Lost)
        );
        assert_eq!(watch.audio(audio(None, Some(2), None), at(start, 30)), None);
        assert!(!watch.due(at(start, 1000)));
        assert!(watch.due(at(start, 2020)));
        assert_eq!(watch.devices(false, Some(FILE), at(start, 2020)), None);
        assert!(!watch.due(at(start, 3000)));
        assert_eq!(
            watch.devices(true, Some(FILE), at(start, 70_000)),
            Some(Output::Back(2))
        );
        assert!(!watch.due(at(start, 80_000)));
        assert_eq!(watch.devices(true, Some(FILE), at(start, 80_000)), None);
    }

    #[test]
    fn a_track_the_user_turns_off_stays_off() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.audio(audio(Some(1), Some(1), Some("wasapi")), start);
        assert_eq!(watch.audio(audio(None, None, None), at(start, 10)), None);
        assert!(!watch.due(at(start, 5000)));
        assert_eq!(watch.devices(true, Some(FILE), at(start, 5000)), None);
        // Seen in two steps: the track first, `aid` after it.
        watch.audio(audio(Some(1), Some(1), Some("wasapi")), at(start, 6000));
        watch.audio(audio(None, Some(1), None), at(start, 6010));
        assert_eq!(watch.audio(audio(None, None, None), at(start, 6020)), None);
        assert_eq!(watch.devices(true, Some(FILE), at(start, 9000)), None);
    }

    #[test]
    fn an_output_that_stays_is_no_loss() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.audio(audio(Some(1), Some(1), Some("wasapi")), start);
        // The end of a file: the track goes, the output stays.
        assert_eq!(
            watch.audio(audio(None, Some(1), Some("wasapi")), at(start, 10)),
            None
        );
        assert!(!watch.due(at(start, 5000)));
    }

    #[test]
    fn a_new_file_or_another_file_forgets_the_track() {
        let start = Instant::now();
        let mut watch = Watch::default();
        watch.audio(audio(None, Some(1), None), start);
        watch.start_file();
        assert!(!watch.due(at(start, 5000)));
        watch.audio(audio(None, Some(1), None), at(start, 6000));
        assert_eq!(
            watch.devices(true, Some("/films/two.mkv"), at(start, 9000)),
            None
        );
        assert!(!watch.due(at(start, 20_000)));
        watch.audio(audio(None, Some(1), None), at(start, 21_000));
        assert_eq!(watch.devices(true, None, at(start, 24_000)), None);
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
