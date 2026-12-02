//! Recognises the format of an uploaded place photo from its first bytes
//! (P39). The file name and the part's `Content-Type` are never trusted: a
//! file `quan-ngon.php.jpg` holding HTML is rejected. Photos are stored as
//! uploaded, without decoding (DECISIONS #36).

/// Largest accepted photo, in bytes: 2 MiB (P39).
pub const MAX_PHOTO_BYTES: usize = 2 * 1024 * 1024;

/// The accepted photo formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoFormat {
    Jpeg,
    Png,
    Webp,
}

impl PhotoFormat {
    /// Extension of the stored file; `/media` derives the `Content-Type`
    /// from it.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
}

const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];
const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// A WebP file is a RIFF container: `RIFF`, a 4-byte size, then `WEBP`.
const RIFF_MAGIC: &[u8] = b"RIFF";
const WEBP_FORM: &[u8] = b"WEBP";

/// The format whose signature `bytes` starts with, or `None`.
pub fn sniff(bytes: &[u8]) -> Option<PhotoFormat> {
    if bytes.starts_with(JPEG_MAGIC) {
        Some(PhotoFormat::Jpeg)
    } else if bytes.starts_with(PNG_MAGIC) {
        Some(PhotoFormat::Png)
    } else if bytes.starts_with(RIFF_MAGIC) && bytes.get(8..12) == Some(WEBP_FORM) {
        Some(PhotoFormat::Webp)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_jpeg_png_webp_by_magic_bytes() {
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00];
        let webp = *b"RIFF\x24\x00\x00\x00WEBPVP8 ";
        assert_eq!(sniff(&jpeg), Some(PhotoFormat::Jpeg));
        assert_eq!(sniff(&png), Some(PhotoFormat::Png));
        assert_eq!(sniff(&webp), Some(PhotoFormat::Webp));
        // The signature alone is enough: nothing is decoded.
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF]), Some(PhotoFormat::Jpeg));
        assert_eq!(sniff(&png[..8]), Some(PhotoFormat::Png));
        assert_eq!(sniff(&webp[..12]), Some(PhotoFormat::Webp));

        assert_eq!(PhotoFormat::Jpeg.extension(), "jpg");
        assert_eq!(PhotoFormat::Png.extension(), "png");
        assert_eq!(PhotoFormat::Webp.extension(), "webp");
    }

    #[test]
    fn rejects_gif_svg_html_and_short_input() {
        let rejected: [&[u8]; 12] = [
            b"GIF89a\x01\x00\x01\x00",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            b"<?xml version=\"1.0\"?><svg/>",
            b"<!DOCTYPE html><html></html>",
            b"%PDF-1.7",
            // RIFF but not WebP (a WAV file).
            b"RIFF\x24\x00\x00\x00WAVEfmt ",
            // Too short for the signatures.
            b"",
            &[0xFF, 0xD8],
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A],
            b"RIFF\x24\x00\x00\x00WEB",
            // A signature that is not at the start does not count.
            &[0x00, 0xFF, 0xD8, 0xFF],
            // PNG with a broken line-ending check byte.
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0B],
        ];
        for bytes in rejected {
            assert_eq!(sniff(bytes), None, "{bytes:?}");
        }
    }
}
