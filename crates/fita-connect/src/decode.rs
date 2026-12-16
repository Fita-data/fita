//! Text encodings: which one a file uses, and reading it as UTF-8 without
//! ever replacing a byte it cannot decode.

use std::io::{self, Read};

use encoding_rs::{DecoderResult, Encoding, UTF_8};

/// Bytes looked at to guess the encoding.
pub const SAMPLE_BYTES: usize = 64 * 1024;

/// Encodings `connector.encoding` accepts, by their WHATWG names.
pub const KNOWN_ENCODINGS: [&str; 7] = [
    "utf-8",
    "windows-1252",
    "iso-8859-1",
    "iso-8859-15",
    "utf-16le",
    "utf-16be",
    "macintosh",
];

/// The encoding named `label`, if it is one fita accepts.
pub fn encoding_for(label: &str) -> Option<&'static Encoding> {
    let wanted = label.trim().to_ascii_lowercase();
    if !KNOWN_ENCODINGS.contains(&wanted.as_str()) {
        return None;
    }
    Encoding::for_label(wanted.as_bytes())
}

/// The encoding of a file and the length of its byte order mark.
#[derive(Debug, Clone, Copy)]
pub struct Sniffed {
    /// The encoding.
    pub encoding: &'static Encoding,
    /// Bytes of byte order mark at the start, to skip.
    pub bom: usize,
}

/// Guesses the encoding from the first bytes of a file: a byte order mark,
/// else UTF-8 if they are valid UTF-8, else the guess of `chardetng`, with
/// the top-level domain of the source's country as a hint (`es`).
pub fn sniff(sample: &[u8], eof: bool, tld: Option<&str>) -> Sniffed {
    if let Some((encoding, bom)) = Encoding::for_bom(sample) {
        return Sniffed { encoding, bom };
    }
    if is_utf8(sample, eof) {
        return Sniffed {
            encoding: UTF_8,
            bom: 0,
        };
    }
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    detector.feed(sample, eof);
    let encoding = detector.guess(tld.map(str::as_bytes), chardetng::Utf8Detection::Deny);
    Sniffed { encoding, bom: 0 }
}

/// Whether `bytes` are UTF-8, allowing a character cut at the end of a
/// sample that is not the whole file.
fn is_utf8(bytes: &[u8], eof: bool) -> bool {
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        Err(error) => !eof && error.error_len().is_none(),
    }
}

/// Whether reading `encoding` needs decoding, or the bytes are already UTF-8.
pub fn needs_decoding(encoding: &'static Encoding) -> bool {
    encoding != UTF_8
}

/// A byte the encoding cannot decode, at a line of the decoded text.
#[derive(Debug)]
pub struct Undecodable {
    /// Line of the decoded text where the byte is, from 1.
    pub line: u64,
    /// The encoding.
    pub encoding: &'static str,
}

impl std::fmt::Display for Undecodable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "line {}: a byte is not valid {}",
            self.line, self.encoding
        )
    }
}

impl std::error::Error for Undecodable {}

/// Reads `inner` in `encoding` and gives UTF-8. A byte that cannot be
/// decoded is an [`Undecodable`] error, never a replacement character.
pub struct DecodeReader<R> {
    inner: R,
    decoder: encoding_rs::Decoder,
    encoding: &'static Encoding,
    input: Vec<u8>,
    input_start: usize,
    input_end: usize,
    output: Vec<u8>,
    output_start: usize,
    output_end: usize,
    eof: bool,
    finished: bool,
    lines: u64,
}

impl<R: Read> DecodeReader<R> {
    /// A reader of `inner`, whose byte order mark, if any, is already skipped.
    pub fn new(inner: R, encoding: &'static Encoding) -> Self {
        Self {
            inner,
            decoder: encoding.new_decoder_without_bom_handling(),
            encoding,
            input: vec![0; 64 * 1024],
            input_start: 0,
            input_end: 0,
            output: vec![0; 192 * 1024],
            output_start: 0,
            output_end: 0,
            eof: false,
            finished: false,
            lines: 1,
        }
    }

    fn fill(&mut self) -> io::Result<()> {
        while self.output_start == self.output_end && !self.finished {
            if self.input_start == self.input_end && !self.eof {
                let read = self.inner.read(&mut self.input)?;
                self.input_start = 0;
                self.input_end = read;
                self.eof = read == 0;
            }
            let (result, read, written) = self.decoder.decode_to_utf8_without_replacement(
                &self.input[self.input_start..self.input_end],
                &mut self.output,
                self.eof,
            );
            self.input_start += read;
            self.output_start = 0;
            self.output_end = written;
            self.lines += self.output[..written]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count() as u64;
            match result {
                DecoderResult::Malformed(_, _) => {
                    let line = self.lines;
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        Undecodable {
                            line,
                            encoding: self.encoding.name(),
                        },
                    ));
                }
                DecoderResult::InputEmpty if self.eof => self.finished = true,
                DecoderResult::InputEmpty | DecoderResult::OutputFull => {}
            }
        }
        Ok(())
    }
}

impl<R: Read> Read for DecodeReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.fill()?;
        let available = self.output_end - self.output_start;
        let count = available.min(buf.len());
        buf[..count].copy_from_slice(&self.output[self.output_start..self.output_start + count]);
        self.output_start += count;
        Ok(count)
    }
}

/// Decodes a whole sample for detection, replacing what it cannot decode:
/// only used to guess the separator, never for values.
pub fn decode_sample(sample: &[u8], encoding: &'static Encoding) -> String {
    let (text, _) = encoding.decode_without_bom_handling(sample);
    text.into_owned()
}
