//! Mixing, the mix check and export.

use analysis::balance;
use serde_json::{json, Value};
use studio::player::Silent;
use studio::server::dispatch;
use studio::Session;

struct Studio(Session, std::path::PathBuf);

impl Studio {
    fn demo(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let out = std::env::var_os("TRANCEMAKR_EXPORT_OUT").map_or(dir, Into::into);
        Self(
            Session::open(out.clone(), Box::new(Silent::default())).unwrap(),
            out,
        )
    }

    fn ok(&mut self, tool: &str, mut args: Value) -> String {
        args["revision"] = self.0.view("")["revision"].clone();
        dispatch(&mut self.0, tool, args)
            .unwrap_or_else(|e| panic!("{tool}: {e}"))
            .text
    }
}

fn read_wav(path: &std::path::Path) -> Vec<[f32; 2]> {
    let mut reader = hound::WavReader::open(path).unwrap();
    let samples: Vec<f32> = reader
        .samples::<i32>()
        .map(|s| s.unwrap() as f32 / 8_388_608.0)
        .collect();
    samples.as_chunks::<2>().0.to_vec()
}

fn decode_flac(path: &std::path::Path) -> Vec<[f32; 2]> {
    use symphonia::core::audio::SampleBuffer;
    let file = std::fs::File::open(path).unwrap();
    let stream = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(
            &Default::default(),
            stream,
            &Default::default(),
            &Default::default(),
        )
        .unwrap()
        .format;
    let mut decoder = symphonia::default::get_codecs()
        .make(
            &format.default_track().unwrap().codec_params,
            &Default::default(),
        )
        .unwrap();
    let mut audio = Vec::new();
    while let Ok(packet) = format.next_packet() {
        let decoded = decoder.decode(&packet).unwrap();
        let mut buffer = SampleBuffer::<i32>::new(decoded.capacity() as u64, *decoded.spec());
        buffer.copy_interleaved_ref(decoded);
        for f in buffer.samples().as_chunks::<2>().0 {
            audio.push([
                (f[0] >> 8) as f32 / 8_388_608.0,
                (f[1] >> 8) as f32 / 8_388_608.0,
            ]);
        }
    }
    audio
}

#[test]
fn exports_hit_their_loudness_and_peak_targets() {
    let mut s = Studio::demo("export");
    for (style, lufs, peak) in [("club", -8.0, -1.0), ("streaming", -10.0, -2.0)] {
        let said = s.ok(
            "export",
            json!({"style": style, "formats": ["wav", "flac", "mp3"], "parts": style == "club"}),
        );
        let file = |ext: &str| {
            s.1.join("exports")
                .join(format!("One wave - track ({style}).{ext}"))
        };
        let measured = balance(&read_wav(&file("wav")), 48_000);
        assert!((measured.lufs - lufs).abs() < 0.5, "{style}: {said}");
        assert!(measured.true_peak_db <= peak, "{style}: {said}");
        // FLAC must give back exactly what the WAV holds.
        assert_eq!(decode_flac(&file("flac")), read_wav(&file("wav")));
        let size = |ext: &str| std::fs::metadata(file(ext)).unwrap().len();
        assert!(size("flac") > 100_000 && size("flac") < size("wav"));
        // 320 kbps: about 40 KB a second.
        assert!(
            (900_000..1_800_000).contains(&size("mp3")),
            "{}",
            size("mp3")
        );
    }
    let parts = s.1.join("exports").join("One wave - parts");
    assert_eq!(std::fs::read_dir(parts).unwrap().count(), 11);
}

#[test]
fn the_mixer_changes_what_is_heard_and_the_check_notices() {
    let mut s = Studio::demo("mixer");
    let check = |s: &mut Studio, args: Value| -> Value {
        serde_json::from_str(&s.ok("check_mix", args)).unwrap()
    };
    let before = check(&mut s, json!({}));
    println!("{before:#}");
    let band = |v: &Value, i: usize| v["measured"]["bands_db"][i].as_f64().unwrap();

    s.ok("set_master", json!({"high_db": 9, "glue": 0.6}));
    let brighter = check(&mut s, json!({}));
    assert!(band(&brighter, 5) > band(&before, 5) + 3.0);
    s.ok("undo", json!({}));

    s.ok("set_master", json!({"bass_db": -15, "drums_db": -15}));
    let thin = check(&mut s, json!({}));
    assert!(
        thin["notes"].to_string().contains("low end is thin"),
        "{thin}"
    );
    s.ok("undo", json!({}));

    for (field, value) in [
        ("low_db", 6.0),
        ("punch", 0.8),
        ("reverb", 0.6),
        ("echo", 0.5),
    ] {
        s.ok("set_mix", json!({"sound": "Lead", field: value}));
    }
    s.ok("set_mix", json!({"sound": "Pad", "mute": true}));
    s.ok("play", json!({"finished": "club"}));

    // A reference is compared by name from its own folder only.
    s.ok("export", json!({"formats": ["mp3", "flac"]}));
    for ext in ["mp3", "flac"] {
        let name = format!("ref.{ext}");
        std::fs::copy(
            s.1.join("exports")
                .join(format!("One wave - track (club).{ext}")),
            s.1.join("references").join(&name),
        )
        .unwrap();
        let same = check(&mut s, json!({"reference": name}));
        assert!(
            same["notes"].to_string().contains("close to the reference"),
            "{same}"
        );
    }
    let outside = dispatch(&mut s.0, "check_mix", json!({"reference": "../x.wav"}));
    assert!(outside.err().unwrap().contains("references folder"));
}
