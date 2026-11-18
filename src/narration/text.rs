//! The text that a voice speaks, and the files that hold what it said.

use std::path::Path;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

/// The extensions of the audio files that a `narration` text must not name.
const AUDIO_EXTENSIONS: [&str; 5] = [".mp3", ".ogg", ".opus", ".wav", ".flac"];

/// The signs that a voice reads aloud, which a spoken text should not hold.
const SIGNS: [char; 16] = [
    '/', '\\', '_', '{', '}', '[', ']', '<', '>', '=', '|', '*', '#', '@', '~', '^',
];

/// The number of hexadecimal digits of the hash that ends the address of an audio file.
const VERSION_DIGITS: usize = 10;

/// The text that a voice speaks: runs of white space become 1 space.
/// `code` also drops the backticks, as a caption and the text of a step have them.
pub fn spoken(text: &str, code: bool) -> String {
    let kept: String = if code {
        text.chars().filter(|c| *c != '`').collect()
    } else {
        text.to_string()
    };
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a `narration` text is the name of an audio file or an address, which `audio` takes.
pub fn names_audio(text: &str) -> bool {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    text.contains("://") || AUDIO_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

/// Whether a character is an arrow or an ellipsis, which a voice reads aloud.
fn is_arrow_or_ellipsis(c: char) -> bool {
    matches!(c, '\u{2026}' | '\u{2190}'..='\u{21ff}' | '\u{27f0}'..='\u{27ff}' | '\u{2900}'..='\u{297f}')
}

/// The signs of a spoken text that a voice reads aloud, each once, in the order of the text.
pub fn signs(text: &str) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for c in text.chars() {
        if (SIGNS.contains(&c) || is_arrow_or_ellipsis(c)) && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// The SHA-256 of `bytes`, as lower case hexadecimal digits.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The hash of a file, as the lock writes it: `sha256:` and the digits.
pub fn file_hash(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(format!("sha256:{}", sha256_hex(&bytes)))
}

/// The version of a file that ends its address after `?v=`: the first digits of its SHA-256.
pub fn version(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut digits = sha256_hex(&bytes);
    digits.truncate(VERSION_DIGITS);
    Ok(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spoken_text_has_single_spaces_and_a_caption_loses_its_backticks() {
        assert_eq!(spoken("  the `dkt`\n  command ", true), "the dkt command");
        assert_eq!(spoken("keep `this`", false), "keep `this`");
    }

    #[test]
    fn a_file_name_or_an_address_is_not_a_text() {
        assert!(names_audio("intro.mp3"));
        assert!(names_audio("voices/a.OGG"));
        assert!(names_audio("https://host/a"));
        assert!(names_audio("x.opus") && names_audio("x.wav") && names_audio("x.flac"));
        assert!(!names_audio("The oven heats up."));
        assert!(!names_audio("an mp3 file"));
    }

    #[test]
    fn the_signs_a_voice_reads_are_found_once() {
        assert_eq!(signs("a/b and c/d"), vec!['/']);
        assert_eq!(signs("x_y = z"), vec!['_', '=']);
        assert_eq!(
            signs("go \u{2192} then\u{2026}"),
            vec!['\u{2192}', '\u{2026}']
        );
        assert!(signs("The oven heats up, degree by degree.").is_empty());
    }

    #[test]
    fn the_version_of_a_file_is_10_digits_of_its_hash() {
        let dir = std::env::temp_dir().join(format!("dkt-narration-text-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.mp3");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(version(&file).unwrap(), "ba7816bf8f");
        assert_eq!(
            file_hash(&file).unwrap(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
