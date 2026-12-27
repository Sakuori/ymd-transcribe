//! What the program says: one JSON object per line. `PROTOCOL.md` describes them.

use std::io::{self, Write};

use serde::Serialize;
use wavo::Word;

pub const PROTOCOL: u32 = 1;

/// Words in a sentence and bytes of their text at most. A line has the text twice and JSON can
/// make it six times longer, so this keeps any line under the 64 KB of the protocol.
const SENTENCE_WORDS: usize = 100;
const SENTENCE_BYTES: usize = 4 * 1024;
/// A silence that ends a sentence even without punctuation.
const PAUSE_MS: u64 = 2_000;

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event<'a> {
    Ready {
        protocol: u32,
        device: &'a str,
        total_ms: u64,
    },
    Segment(Segment<'a>),
    Progress {
        done_ms: u64,
    },
    Done {
        #[serde(skip_serializing_if = "Option::is_none")]
        language: Option<&'a str>,
    },
    Error {
        kind: Kind,
        detail: &'a str,
    },
}

/// A sentence, with times from the start of the audio.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Segment<'a> {
    pub t0: u64,
    pub t1: u64,
    pub text: String,
    pub words: Vec<(u64, u64, &'a str)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The graphics card failed: the processor may do it.
    Gpu,
    Model,
    Audio,
    /// The model doesn't know the language.
    Language,
    Internal,
}

/// Writes an event and sends it right away. It fails when nobody is reading any more.
pub fn say(out: &mut impl Write, event: &Event) -> io::Result<()> {
    serde_json::to_writer(&mut *out, event)?;
    out.write_all(b"\n")?;
    out.flush()
}

/// The words of a piece of audio, from `start_ms` to `end_ms`, as sentences. Their times never go
/// back, whatever the model says.
pub fn sentences(words: &[Word], start_ms: u64, end_ms: u64) -> Vec<Segment<'_>> {
    let at = |ms: u32| (start_ms + u64::from(ms)).min(end_ms);
    let mut out: Vec<Segment> = Vec::new();
    let mut open = false;
    let (mut started, mut ended) = (start_ms, start_ms);
    for word in words {
        let pause = at(word.start_ms).saturating_sub(ended) >= PAUSE_MS;
        let t0 = at(word.start_ms).max(started);
        let t1 = at(word.end_ms).max(ended).max(t0);
        (started, ended) = (t0, t1);
        let text = &word.text[..word.text.floor_char_boundary(SENTENCE_BYTES)];
        let fits = |s: &Segment| {
            s.words.len() < SENTENCE_WORDS && s.text.len() + text.len() < SENTENCE_BYTES
        };
        match out.last_mut() {
            Some(s) if open && !pause && fits(s) => {
                s.text.push(' ');
                s.text.push_str(text);
                s.t1 = t1;
                s.words.push((t0, t1, text));
            }
            _ => out.push(Segment {
                t0,
                t1,
                text: text.to_string(),
                words: vec![(t0, t1, text)],
            }),
        }
        open = !ends_sentence(text);
    }
    out
}

fn ends_sentence(word: &str) -> bool {
    word.trim_end_matches(['"', '\'', '”', '’', '»', ')', ']'])
        .ends_with(['.', '?', '!', '…'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(start_ms: u32, end_ms: u32, text: &str) -> Word {
        let mut word = Word::default();
        (word.start_ms, word.end_ms, word.text) = (start_ms, end_ms, text.to_string());
        word
    }

    fn line(event: &Event) -> String {
        let mut out = Vec::new();
        say(&mut out, event).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn speaks_the_protocol() {
        let ready = Event::Ready {
            protocol: PROTOCOL,
            device: "gpu",
            total_ms: 3_600_000,
        };
        assert_eq!(
            line(&ready),
            "{\"type\":\"ready\",\"protocol\":1,\"device\":\"gpu\",\"total_ms\":3600000}\n"
        );
        let words = [word(0, 320, "«Hola"), word(340, 410, "a\ntodos».")];
        let segment = sentences(&words, 0, 4_200).remove(0);
        assert_eq!(
            line(&Event::Segment(segment)),
            "{\"type\":\"segment\",\"t0\":0,\"t1\":410,\"text\":\"«Hola a\\ntodos».\",\
             \"words\":[[0,320,\"«Hola\"],[340,410,\"a\\ntodos».\"]]}\n"
        );
        assert_eq!(
            line(&Event::Progress { done_ms: 28_400 }),
            "{\"type\":\"progress\",\"done_ms\":28400}\n"
        );
        assert_eq!(
            line(&Event::Done { language: None }),
            "{\"type\":\"done\"}\n"
        );
        let error = Event::Error {
            kind: Kind::Gpu,
            detail: "lost",
        };
        assert_eq!(
            line(&error),
            "{\"type\":\"error\",\"kind\":\"gpu\",\"detail\":\"lost\"}\n"
        );
    }

    #[test]
    fn a_sentence_ends_at_its_punctuation_or_at_a_pause() {
        let words = [
            word(0, 200, "¿Qué"),
            word(200, 400, "tal?"),
            word(500, 700, "(Bien.)"),
            word(800, 900, "Y"),
            word(2_900, 3_000, "tú"),
        ];
        let got = sentences(&words, 60_000, 62_950);
        let texts: Vec<_> = got.iter().map(|s| (s.t0, s.t1, s.text.as_str())).collect();
        assert_eq!(
            texts,
            [
                (60_000, 60_400, "¿Qué tal?"),
                (60_500, 60_700, "(Bien.)"),
                (60_800, 60_900, "Y"),
                // Never past the end of its piece.
                (62_900, 62_950, "tú"),
            ]
        );
        assert!(sentences(&[], 0, 10).is_empty());
    }

    #[test]
    fn times_never_go_back() {
        let words = [
            word(500, 900, "a"),
            word(400, 700, "b."),
            word(300, 200, "c"),
            word(950, 960, "d"),
        ];
        let got = sentences(&words, 0, 1_000);
        let times: Vec<_> = got.iter().flat_map(|s| &s.words).collect();
        assert_eq!(
            times,
            [
                &(500, 900, "a"),
                &(500, 900, "b."),
                &(500, 900, "c"),
                &(950, 960, "d")
            ]
        );
    }

    #[test]
    fn a_line_never_gets_too_long() {
        // Each of these characters takes six in JSON.
        let hostile = "\u{1}".repeat(3_000);
        let endless = "ñ".repeat(100_000);
        for (text, lines) in [
            ("palabra", 10),
            (hostile.as_str(), 1_000),
            (&endless, 1_000),
        ] {
            let words: Vec<Word> = (0..1_000)
                .map(|i| word(i * 60, i * 60 + 50, text))
                .collect();
            let got = sentences(&words, 0, 60_000);
            assert_eq!(got.len(), lines);
            for segment in got {
                assert!(line(&Event::Segment(segment)).len() < 64 * 1024);
            }
        }
    }
}
