use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use banelit_core::fx::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl ClipRect {
    pub fn intersect(self, other: Self) -> Self {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0),
            h: (y1 - y0).max(0),
        }
    }
}

/// sRGB RGBA8888 integer framebuffer.
pub struct Framebuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Framebuffer {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        Self {
            width,
            height,
            pixels: vec![0; len],
        }
    }

    pub fn new_white(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        Self {
            width,
            height,
            pixels: vec![255; len],
        }
    }

    pub fn clear(&mut self, color: Color) {
        for px in self.pixels.as_chunks_mut::<4>().0 {
            px[0] = color.r;
            px[1] = color.g;
            px[2] = color.b;
            px[3] = color.a;
        }
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Color, coverage: u8) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || coverage == 0 {
            return;
        }
        let a = if coverage == 255 {
            color.a
        } else {
            ((color.a as u16 * coverage as u16 + 127) / 255) as u8
        };
        if a == 0 {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        if a == 255 {
            self.pixels[idx] = color.r;
            self.pixels[idx + 1] = color.g;
            self.pixels[idx + 2] = color.b;
            self.pixels[idx + 3] = 255;
            return;
        }
        let inv = 255 - a as u16;
        let a16 = a as u16;
        self.pixels[idx] =
            ((color.r as u16 * a16 + self.pixels[idx] as u16 * inv + 127) / 255) as u8;
        self.pixels[idx + 1] =
            ((color.g as u16 * a16 + self.pixels[idx + 1] as u16 * inv + 127) / 255) as u8;
        self.pixels[idx + 2] =
            ((color.b as u16 * a16 + self.pixels[idx + 2] as u16 * inv + 127) / 255) as u8;
        self.pixels[idx + 3] =
            (a16 + ((self.pixels[idx + 3] as u16 * inv + 127) / 255)).min(255) as u8;
    }

    pub fn fill_rect_clipped(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: Color,
        clip: ClipRect,
    ) {
        if color.a == 0 || w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(clip.x).max(0);
        let y0 = y.max(clip.y).max(0);
        let x1 = (x + w).min(clip.x + clip.w).min(self.width as i32);
        let y1 = (y + h).min(clip.y + clip.h).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_pixel(px, py, color, 255);
            }
        }
    }

    /// Integer-only rounded rectangle using 4x4 subpixel supersampling in corner quadrants.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_rounded_rect_clipped(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        color: Color,
        clip: ClipRect,
    ) {
        if radius <= 0 {
            self.fill_rect_clipped(x, y, w, h, color, clip);
            return;
        }
        if color.a == 0 || w <= 0 || h <= 0 {
            return;
        }
        let r = radius.min(w / 2).min(h / 2);
        let x0 = x.max(clip.x).max(0);
        let y0 = y.max(clip.y).max(0);
        let x1 = (x + w).min(clip.x + clip.w).min(self.width as i32);
        let y1 = (y + h).min(clip.y + clip.h).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }

        // Scale to 4x4 subpixel space (center of subpixel (sx, sy) is 8*px + 2*sx + 1 in 8x space)
        let r8 = (r * 8) as i64;
        let r_sq = r8 * r8;
        let cx_left = ((x + r) * 8) as i64;
        let cx_right = ((x + w - r) * 8) as i64;
        let cy_top = ((y + r) * 8) as i64;
        let cy_bot = ((y + h - r) * 8) as i64;

        for py in y0..y1 {
            for px in x0..x1 {
                let in_x_mid = px >= x + r && px < x + w - r;
                let in_y_mid = py >= y + r && py < y + h - r;
                if in_x_mid || in_y_mid {
                    self.blend_pixel(px, py, color, 255);
                    continue;
                }
                let cx = if px < x + r { cx_left } else { cx_right };
                let cy = if py < y + r { cy_top } else { cy_bot };
                let mut hits = 0u16;
                for sy in 0..4 {
                    let s_y = (py * 8 + sy * 2 + 1) as i64;
                    let dy = s_y - cy;
                    for sx in 0..4 {
                        let s_x = (px * 8 + sx * 2 + 1) as i64;
                        let dx = s_x - cx;
                        if dx * dx + dy * dy <= r_sq {
                            hits += 1;
                        }
                    }
                }
                let cov = ((hits * 255 + 8) / 16) as u8;
                self.blend_pixel(px, py, color, cov);
            }
        }
    }

    pub fn encode_png(&self) -> io::Result<Vec<u8>> {
        let mut buf = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut buf, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(io::Error::other)?;
            writer
                .write_image_data(&self.pixels)
                .map_err(io::Error::other)?;
        }
        Ok(buf)
    }

    pub fn write_png(&self, path: &Path) -> io::Result<()> {
        let file = File::create(path)?;
        let w = BufWriter::new(file);
        let mut encoder = png::Encoder::new(w, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer
            .write_image_data(&self.pixels)
            .map_err(io::Error::other)?;
        Ok(())
    }
}
