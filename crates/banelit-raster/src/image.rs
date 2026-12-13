use std::io::Cursor;
use std::sync::Arc;

use banelit_core::fx::Color;

use crate::framebuffer::{ClipRect, Framebuffer};

/// Decoded RGBA8 image buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decode an image from a `data:` URI or local file path.
pub fn decode_image_src(src: &str) -> Option<Arc<DecodedImage>> {
    let bytes = if let Some(rest) = src.strip_prefix("data:") {
        let (_, payload) = rest.split_once(";base64,")?;
        decode_base64(payload)?
    } else {
        std::fs::read(src).ok()?
    };
    decode_image_bytes(&bytes).map(Arc::new)
}

/// Decode PNG or JPEG bytes into an RGBA8 image.
pub fn decode_image_bytes(bytes: &[u8]) -> Option<DecodedImage> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return decode_png(bytes);
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        return decode_jpeg(bytes);
    }
    None
}

fn decode_png(bytes: &[u8]) -> Option<DecodedImage> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some(DecodedImage {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn decode_jpeg(bytes: &[u8]) -> Option<DecodedImage> {
    let mut decoder = zune_jpeg::JpegDecoder::new(bytes);
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let w = info.width as u32;
    let h = info.height as u32;
    let components = info.components as usize;
    let rgba = match components {
        3 => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        1 => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        4 => pixels,
        _ => return None,
    };
    Some(DecodedImage {
        width: w,
        height: h,
        rgba,
    })
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Blit an RGBA8 image scaled into `(x, y, w, h)` using deterministic integer nearest-neighbor.
pub fn blit_image_clipped(
    fb: &mut Framebuffer,
    img: &DecodedImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    clip: ClipRect,
) {
    if w <= 0 || h <= 0 || img.width == 0 || img.height == 0 {
        return;
    }
    let x0 = x.max(clip.x).max(0);
    let y0 = y.max(clip.y).max(0);
    let x1 = (x + w).min(clip.x + clip.w).min(fb.width as i32);
    let y1 = (y + h).min(clip.y + clip.h).min(fb.height as i32);

    for py in y0..y1 {
        let sy = (((py - y) as i64 * img.height as i64) / h as i64) as usize;
        let row_off = sy * img.width as usize * 4;
        for px in x0..x1 {
            let sx = (((px - x) as i64 * img.width as i64) / w as i64) as usize;
            let idx = row_off + sx * 4;
            let color = Color::rgba(
                img.rgba[idx],
                img.rgba[idx + 1],
                img.rgba[idx + 2],
                img.rgba[idx + 3],
            );
            fb.blend_pixel(px, py, color, 255);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_png_data_uri() {
        let mut fb = Framebuffer::new(2, 2);
        fb.clear(Color::rgb(12, 34, 56));
        let png_bytes = fb.encode_png().unwrap();
        let decoded = decode_image_bytes(&png_bytes).unwrap();
        assert_eq!(decoded.width, 2);
        assert_eq!(decoded.height, 2);
        assert_eq!(&decoded.rgba[0..4], &[12, 34, 56, 255]);
    }

    #[test]
    fn decode_base64_roundtrip() {
        let raw = decode_base64("SGVsbG8=").unwrap();
        assert_eq!(raw, b"Hello");
    }

    #[test]
    fn decode_minimal_jpeg_header_or_reject_garbage() {
        assert!(decode_image_bytes(b"not an image").is_none());
    }
}
