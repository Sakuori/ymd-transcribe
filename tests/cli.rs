//! The program as ymd runs it. The tests that transcribe need a model, so they are ignored unless
//! asked for:
//!
//! `YMD_TRANSCRIBE_MODEL=/path/to/model.gguf cargo test --release -- --include-ignored`
//!
//! `YMD_TRANSCRIBE_BIN` tests another copy of the program, such as the one of a package.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

/// Kennedy's inaugural address, 11 s, in the public domain.
const SPEECH: &[u8] = include_bytes!("jfk.pcm");

fn program() -> Command {
    let built = env!("CARGO_BIN_EXE_ymd-transcribe");
    Command::new(std::env::var_os("YMD_TRANSCRIBE_BIN").unwrap_or(built.into()))
}

fn model() -> PathBuf {
    std::env::var_os("YMD_TRANSCRIBE_MODEL")
        .expect("YMD_TRANSCRIBE_MODEL is not set")
        .into()
}

struct Audio(PathBuf);

impl Audio {
    /// The name has a space, quotes and accents, as those of the people do.
    fn new(name: &str, bytes: &[u8]) -> Self {
        let name = format!("ymd {} «{name}» ñ.pcm", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Whether it ended well, and what it said.
fn run(audio: &Path, model: &Path, more: &[&str]) -> (bool, Vec<Value>) {
    let mut command = program();
    command.args(["--protocol", "1"]).args(more);
    command.arg("--audio").arg(audio).arg("--model").arg(model);
    let output = command.stderr(Stdio::inherit()).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let lines = text.lines().map(|l| serde_json::from_str(l).expect(l));
    (output.status.success(), lines.collect())
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["type"].as_str().unwrap()).collect()
}

#[test]
fn says_its_version() {
    let output = program().arg("--version").output().unwrap();
    let version = concat!("ymd-transcribe ", env!("CARGO_PKG_VERSION"), "\n");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), version);
    assert!(output.status.success());
}

#[test]
fn says_why_it_fails() {
    let (good, empty) = (Audio::new("good", SPEECH), Audio::new("empty", b""));
    let missing = Path::new("missing.gguf");
    // Any file that is not a model.
    let broken = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    for (audio, model, more, kind) in [
        (&good.0, missing, &[][..], "model"),
        (&good.0, &broken, &["--backend", "cpu"], "model"),
        (&empty.0, missing, &[], "audio"),
        (&good.0, missing, &["--nonsense", "1"], "internal"),
        (&good.0, missing, &["/private/a.pcm", "1"], "internal"),
    ] {
        let (ok, events) = run(audio, model, more);
        assert!(!ok, "{kind}");
        assert_eq!(kinds(&events), ["error"], "{kind}");
        assert_eq!(events[0]["kind"], kind);
        let detail = events[0]["detail"].as_str().unwrap();
        assert!(!detail.is_empty());
        for path in ["private", "missing.gguf", "Cargo.toml", ".pcm"] {
            assert!(!detail.contains(path), "{kind}: {detail}");
        }
    }
}

/// Over a minute, so that it goes in two pieces, on `backend`.
fn transcribes(backend: &str) -> Vec<Value> {
    const TIMES: usize = 6;
    let audio = Audio::new(backend, &SPEECH.repeat(TIMES));
    let (ok, events) = run(
        &audio.0,
        &model(),
        &["--backend", backend, "--language", "en"],
    );
    assert!(ok, "{events:?}");

    let ready = &events[0];
    assert_eq!(
        (&ready["type"], &ready["protocol"]),
        (&"ready".into(), &1.into())
    );
    assert_eq!(ready["total_ms"], 66_000);
    assert_eq!(events.last().unwrap()["type"], "done");

    let of = |kind| events.iter().filter(move |e| e["type"] == kind);
    let done: Vec<u64> = of("progress")
        .map(|e| e["done_ms"].as_u64().unwrap())
        .collect();
    assert_eq!(done.len(), 2);
    assert!(done[0] < done[1] && done[1] == 66_000);

    let mut text = String::new();
    let (mut started, mut ended) = (0, 0);
    for segment in of("segment") {
        let words = segment["words"].as_array().unwrap();
        for word in words {
            let (t0, t1) = (word[0].as_u64().unwrap(), word[1].as_u64().unwrap());
            assert!(started <= t0 && t0 <= t1, "{segment}");
            assert!(ended <= t1 && t1 <= 66_000, "{segment}");
            (started, ended) = (t0, t1);
        }
        assert_eq!(
            (&segment["t0"], &segment["t1"]),
            (&words[0][0], &words[words.len() - 1][1])
        );
        text = text + segment["text"].as_str().unwrap() + " ";
    }
    let said = text.to_lowercase().matches("your country").count();
    assert_eq!(said, 2 * TIMES, "{text}");
    events
}

#[test]
#[ignore = "needs a model"]
fn transcribes_on_the_processor() {
    assert_eq!(transcribes("cpu")[0]["device"], "cpu");
}

/// With a graphics card if there is one, and without it if there is not.
#[test]
#[ignore = "needs a model"]
fn transcribes_wherever_it_can() {
    transcribes("auto");
}

#[test]
#[ignore = "needs a model"]
fn silence_has_no_text_and_unknown_languages_are_refused() {
    let silence = Audio::new("silence", &[0; 32_000 * 5]);
    let (ok, events) = run(&silence.0, &model(), &["--backend", "cpu"]);
    assert!(ok);
    assert_eq!(kinds(&events), ["ready", "progress", "done"]);

    let more = ["--backend", "cpu", "--language", "ja"];
    let (ok, events) = run(&silence.0, &model(), &more);
    assert!(!ok);
    assert_eq!(
        (kinds(&events), &events[0]["kind"]),
        (vec!["error"], &"language".into())
    );
}
