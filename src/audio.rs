//! The audio, piece by piece: 16 kHz mono samples of 16 bits, little-endian and without a header.
//! Only one piece is in memory, so an hour takes as much as a minute.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

/// Samples in a millisecond.
const MS: u64 = 16;
/// The longest piece, which is the one `wavo` uses for Parakeet: longer ones are slower.
const PIECE_MS: u32 = 60_000;
/// What must follow a piece for its end to be the one `wavo::split` would choose with the whole
/// audio at hand.
const AHEAD_MS: u32 = 1_000;

pub struct Audio {
    file: BufReader<File>,
    total: u64,
    /// Samples still in the file.
    left: u64,
    /// Read, and not yet given out.
    buffer: Vec<f32>,
    /// Samples already given out.
    given: u64,
}

/// A stretch of audio that ends at a quiet moment.
pub struct Piece {
    pub start_ms: u64,
    pub end_ms: u64,
    pub samples: Vec<f32>,
}

impl Audio {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let bytes = file.metadata()?.len();
        if bytes == 0 || bytes % 2 != 0 {
            let why = format!("{bytes} bytes are not 16-bit samples");
            return Err(io::Error::new(io::ErrorKind::InvalidData, why));
        }
        Ok(Self {
            file: BufReader::new(file),
            total: bytes / 2,
            left: bytes / 2,
            buffer: Vec::new(),
            given: 0,
        })
    }

    pub fn total_ms(&self) -> u64 {
        self.total / MS
    }

    /// The next piece, or `None` at the end. A file that got shorter is an error.
    pub fn next_piece(&mut self) -> io::Result<Option<Piece>> {
        self.fill()?;
        if self.buffer.is_empty() {
            return Ok(None);
        }
        let cut = wavo::split(&self.buffer, PIECE_MS)
            .first()
            .map_or(self.buffer.len(), |first| first.end);
        let rest = self.buffer.split_off(cut);
        let samples = std::mem::replace(&mut self.buffer, rest);
        let start_ms = self.given / MS;
        self.given += samples.len() as u64;
        Ok(Some(Piece {
            start_ms,
            end_ms: self.given / MS,
            samples,
        }))
    }

    fn fill(&mut self) -> io::Result<()> {
        let wanted = u64::from(PIECE_MS + AHEAD_MS) * MS - self.buffer.len() as u64;
        let count = wanted.min(self.left);
        let mut bytes = vec![0; count as usize * 2];
        self.file.read_exact(&mut bytes)?;
        self.left -= count;
        let (samples, _) = bytes.as_chunks();
        let sample = |bytes: &[u8; 2]| f32::from(i16::from_le_bytes(*bytes)) / 32768.0;
        self.buffer.extend(samples.iter().map(sample));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("ymd-{}-{name}.pcm", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Noise whose level goes up and down, so that there are quiet moments to cut at.
    fn noise(samples: usize) -> Vec<i16> {
        let mut seed = 7_u32;
        let level = |i: usize| 200.0 + 9_000.0 * (i as f32 / 23_000.0).sin().abs();
        (0..samples)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 16) as f32 / 65_536.0 * level(i)) as i16
            })
            .collect()
    }

    #[test]
    fn cuts_where_it_would_with_the_whole_audio() {
        for seconds in [1, 59, 60, 61, 62, 125, 200] {
            let audio = noise(seconds * 16_000 + 7);
            let bytes: Vec<u8> = audio.iter().flat_map(|s| s.to_le_bytes()).collect();
            let path = file(&format!("cuts-{seconds}"), &bytes);
            let mut pieces = Audio::open(&path).unwrap();
            let whole: Vec<f32> = audio.iter().map(|s| f32::from(*s) / 32768.0).collect();
            for range in wavo::split(&whole, PIECE_MS) {
                let piece = pieces.next_piece().unwrap().unwrap();
                assert_eq!(piece.start_ms, range.start as u64 / MS, "{seconds} s");
                assert_eq!(piece.end_ms, range.end as u64 / MS, "{seconds} s");
                assert!(piece.samples == whole[range], "{seconds} s");
            }
            assert!(pieces.next_piece().unwrap().is_none(), "{seconds} s");
            assert_eq!(pieces.total_ms(), seconds as u64 * 1_000);
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn refuses_what_is_not_audio() {
        for (name, bytes) in [("empty", &[][..]), ("odd", &[1, 2, 3][..])] {
            let path = file(name, bytes);
            assert!(Audio::open(&path).is_err(), "{name}");
            std::fs::remove_file(path).unwrap();
        }
        assert!(Audio::open(Path::new("missing.pcm")).is_err());
    }
}
