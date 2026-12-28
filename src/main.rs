//! Speech to text for [ymd](https://github.com/Sakuori/ymd): reads a file of samples and writes
//! the sentences with their times, as `PROTOCOL.md` says. It has no network code and writes no
//! files.

mod args;
mod audio;
mod events;

use std::io::{self, Write};
use std::process::ExitCode;

use args::Args;
use audio::Audio;
use events::{Event, Kind, PROTOCOL, say};
use wavo::{Backend, Device, DeviceKind, Model};

/// Why it could not finish.
enum Failure {
    Told(Kind, String),
    /// Nobody is reading: there is no one to tell.
    Unheard,
}

impl From<wavo::Error> for Failure {
    fn from(error: wavo::Error) -> Self {
        let kind = match &error {
            wavo::Error::Io(_) | wavo::Error::Model(_) => Kind::Model,
            wavo::Error::Adapter(_) => Kind::Gpu,
            wavo::Error::Language(_) => Kind::Language,
            e if e.is_fatal() => Kind::Gpu,
            _ => Kind::Internal,
        };
        Self::Told(kind, error.to_string())
    }
}

/// Says something to whoever runs the program.
fn tell(out: &mut impl Write, event: &Event) -> Result<(), Failure> {
    say(out, event).map_err(|_| Failure::Unheard)
}

/// Characters of `detail`: what a report needs, however long the driver of the card gets.
const DETAIL_CHARS: usize = 300;

/// The graphics card if there is a real one. `Backend::Auto` decides the same, but on a Mac it
/// also opens and cleans the folder where programs that use wavo keep their prepared models.
fn best_backend() -> Backend {
    let real = |d: &Device| {
        !matches!(
            d.kind,
            DeviceKind::SoftwareGpu | DeviceKind::NeuralEngine | DeviceKind::Cpu
        )
    };
    match wavo::devices() {
        Ok(devices) if devices.first().is_some_and(real) => Backend::Gpu,
        _ => Backend::Cpu,
    }
}

fn main() -> ExitCode {
    let mut out = io::stdout().lock();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--version") {
        let version = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));
        return match writeln!(out, "{version}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let done = args::parse(args)
        .map_err(|why| Failure::Told(Kind::Internal, why))
        .and_then(|args| transcribe(&args, &mut out));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Unheard) => ExitCode::FAILURE,
        Err(Failure::Told(kind, detail)) => {
            let detail: String = detail.chars().take(DETAIL_CHARS).collect();
            let detail = &detail;
            // The exit code says it failed even if this can't be read.
            let _ = say(&mut out, &Event::Error { kind, detail });
            ExitCode::FAILURE
        }
    }
}

fn transcribe(args: &Args, out: &mut impl Write) -> Result<(), Failure> {
    let unreadable = |e: io::Error| Failure::Told(Kind::Audio, e.to_string());
    let mut audio = Audio::open(&args.audio).map_err(unreadable)?;
    let backend = if args.cpu {
        Backend::Cpu
    } else {
        best_backend()
    };
    let model = Model::load_with(&args.model, backend)?;
    let mut options = wavo::Options::default();
    if let Some(language) = &args.language {
        if !model.languages().contains(language) {
            let why = "the model doesn't know that language".to_string();
            return Err(Failure::Told(Kind::Language, why));
        }
        // Parakeet knows it and can't be told.
        options.language = model.takes_language().then(|| language.to_string());
    }
    let device = match model.device().kind {
        DeviceKind::Cpu => "cpu",
        _ => "gpu",
    };
    tell(
        out,
        &Event::Ready {
            protocol: PROTOCOL,
            device,
            total_ms: audio.total_ms(),
        },
    )?;

    let mut language = None;
    while let Some(piece) = audio.next_piece().map_err(unreadable)? {
        let heard = model.transcribe_with(&piece.samples, &options)?;
        for segment in events::sentences(&heard.words(), piece.start_ms, piece.end_ms) {
            tell(out, &Event::Segment(segment))?;
        }
        tell(
            out,
            &Event::Progress {
                done_ms: piece.end_ms,
            },
        )?;
        language = language.or(heard.language);
    }
    let language = language.as_deref();
    tell(out, &Event::Done { language })
}
