//! The command line. Paths are kept as the system gives them, so any name works.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::events::PROTOCOL;

#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    pub audio: PathBuf,
    pub model: PathBuf,
    /// Runs on the processor even if there is a graphics card.
    pub cpu: bool,
    /// The language that is spoken, as an ISO 639-1 code.
    pub language: Option<String>,
}

/// Reads the arguments that follow the name of the program. What it says of a wrong one never
/// repeats it, since it could be a path.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Args, String> {
    let (mut audio, mut model, mut language) = (None, None, None);
    let (mut cpu, mut protocol) = (false, None);
    let mut args = args.into_iter();
    while let Some(name) = args.next() {
        let name = name.to_string_lossy().into_owned();
        let value = args.next().ok_or("an argument has no value")?;
        let text = value.to_string_lossy().into_owned();
        match name.as_str() {
            "--protocol" => protocol = Some(text),
            "--audio" => audio = Some(PathBuf::from(value)),
            "--model" => model = Some(PathBuf::from(value)),
            "--language" => language = Some(text),
            "--backend" => {
                cpu = match text.as_str() {
                    "auto" => false,
                    "cpu" => true,
                    _ => return Err("--backend is auto or cpu".into()),
                }
            }
            _ => return Err("there is an unknown argument".into()),
        }
    }
    if protocol.as_deref() != Some(PROTOCOL.to_string().as_str()) {
        return Err(format!("this version speaks --protocol {PROTOCOL}"));
    }
    Ok(Args {
        audio: audio.ok_or("--audio is missing")?,
        model: model.ok_or("--model is missing")?,
        cpu,
        language,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Result<Args, String> {
        parse(line.split_whitespace().map(OsString::from))
    }

    #[test]
    fn reads_what_ymd_sends() {
        let args =
            read("--protocol 1 --audio a.pcm --model m.gguf --backend cpu --language es").unwrap();
        assert_eq!(
            args,
            Args {
                audio: "a.pcm".into(),
                model: "m.gguf".into(),
                cpu: true,
                language: Some("es".into()),
            }
        );
        let args = read("--protocol 1 --backend auto --model m.gguf --audio a.pcm").unwrap();
        assert!(!args.cpu && args.language.is_none());
    }

    #[test]
    fn says_what_is_wrong() {
        for (line, why) in [
            ("--audio a --model m", "--protocol 1"),
            ("--protocol 2 --audio a --model m", "--protocol 1"),
            ("--protocol 1 --model m", "--audio is missing"),
            ("--protocol 1 --audio a", "--model is missing"),
            ("--protocol 1 --audio", "has no value"),
            (
                "--protocol 1 --audio a --model m --backend /private/a.pcm",
                "auto or cpu",
            ),
            (
                "--protocol 1 --audio a --model m /private/a.pcm v",
                "unknown argument",
            ),
        ] {
            let error = read(line).unwrap_err();
            assert!(error.contains(why), "{line}: {error}");
            assert!(!error.contains("private"), "{line}: {error}");
        }
    }
}
