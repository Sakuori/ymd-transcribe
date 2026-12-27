//! What the program says: one JSON object per line. `PROTOCOL.md` describes them.

use std::io::{self, Write};

use serde::Serialize;
use wavo::Word;

pub const PROTOCOL: u32 = 1;

/// Words in a sentence at most, so that no line gets near the limit of the protocol.
const SENTENCE_WORDS: usize = 100;
/// A silence that ends a sentence even without punctuation.
const PAUSE_MS: u32 = 2_000;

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

/// The words of a piece of audio, from `start_ms` to `end_ms`, as sentences.
pub fn sentences(words: &[Word], start_ms: u64, end_ms: u64) -> Vec<Segment<'_>> {
    let at = |ms: u32| (start_ms + u64::from(ms)).min(end_ms);
    let mut out: Vec<Segment> = Vec::new();
    let mut open = false;
    let mut last = 0;
    for word in words {
        let (t0, t1) = (at(word.start_ms), at(word.end_ms));
        let timed = (t0, t1, word.text.as_str());
        let pause = word.start_ms.saturating_sub(last) >= PAUSE_MS;
        last = word.end_ms;
        match out.last_mut() {
            Some(s) if open && !pause && s.words.len() < SENTENCE_WORDS => {
                s.text.push(' ');
                s.text.push_str(&word.text);
                s.t1 = t1;
                s.words.push(timed);
            }
            _ => out.push(Segment {
                t0,
                t1,
                text: word.text.to_string(),
                words: vec![timed],
            }),
        }
        open = !ends_sentence(&word.text);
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
    fn a_line_never_gets_too_long() {
        let words: Vec<Word> = (0..1_000)
            .map(|i| word(i * 60, i * 60 + 50, "palabra"))
            .collect();
        let got = sentences(&words, 0, 60_000);
        assert_eq!(got.len(), 10);
        for segment in got {
            assert!(line(&Event::Segment(segment)).len() < 64 * 1024);
        }
    }
}
