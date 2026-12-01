//! The sound device's loss and return (`rvp_app::audio::output`) with
//! headless libmpv: an output that cannot open (a file in a missing
//! folder, as the last sound device gone on a desktop) makes mpv drop the
//! audio track, RVP says so, and once an output opens again RVP selects
//! the track again by itself. No window, no sound.

use std::time::{Duration, Instant};

use rvp_app::audio::output::{RETRY, has_device};
use rvp_app::{App, Settings, UiRequest};
use rvp_engine::{Engine, EngineOptions, PropertyId};

const LONG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/media/fixture-60s.mkv"
);

/// Drains for `ms` and returns the notices shown meanwhile.
fn pump(app: &mut App, engine: &Engine, ms: u64) -> Vec<String> {
    let mut notices = Vec::new();
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        for request in app.drain(engine, Instant::now()).requests {
            if let UiRequest::Osd(text) = request {
                notices.push(text);
            }
        }
    }
    notices
}

#[test]
fn the_track_comes_back_when_an_output_opens_again() {
    let dir = std::env::temp_dir().join(format!("rvp-output-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let engine = Engine::new(&EngineOptions::headless()).expect("engine");
    let settings = Settings {
        reopen_last_file: false,
        remember_positions: false,
        ipc_server: String::new(),
        ..Settings::default()
    };
    let mut app = App::new(settings, &dir).expect("app");
    app.start(&engine, &[LONG.to_owned()]).expect("start");
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.model.int(PropertyId::CurrentAudio) != Some(1)
        || app.model.text(PropertyId::CurrentAo).is_none()
    {
        assert!(Instant::now() < deadline, "the file plays with sound");
        pump(&mut app, &engine, 20);
    }

    // The output goes: mpv drops the track, RVP says so.
    let missing = dir.join("missing").join("out.wav");
    engine
        .set_text("ao-pcm-file", &missing.display().to_string())
        .expect("file");
    engine.set_text("ao", "pcm").expect("ao");
    engine.command("ao-reload", &[]).expect("reload");
    let mut notices = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.model.int(PropertyId::CurrentAudio).is_some() {
        assert!(Instant::now() < deadline, "the track goes");
        notices.extend(pump(&mut app, &engine, 20));
    }
    notices.extend(pump(&mut app, &engine, 200));
    assert!(
        notices
            .iter()
            .any(|notice| notice == "Audio: no sound device"),
        "{notices:?}"
    );

    // An output opens again. RVP reads the device list every RETRY while
    // the track waits, and takes the track back once a device is named:
    // where the system names none (a build machine without sound), the
    // track waits on.
    engine.set_text("ao", "null").expect("ao");
    let listed = engine
        .get_text("audio-device-list")
        .is_some_and(|list| has_device(&list));
    let deadline = Instant::now() + RETRY * 3;
    while app.model.int(PropertyId::CurrentAudio).is_none() && Instant::now() < deadline {
        pump(&mut app, &engine, 50);
    }
    if listed {
        assert_eq!(app.model.int(PropertyId::CurrentAudio), Some(1));
        assert_eq!(app.model.text(PropertyId::CurrentAo), Some("null"));
    } else {
        eprintln!("note: no sound device is listed here; the track waits for one");
        assert_eq!(app.model.int(PropertyId::CurrentAudio), None);
    }
    engine.quit().expect("quit");
    let _ = std::fs::remove_dir_all(&dir);
}
