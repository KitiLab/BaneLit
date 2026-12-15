pub mod display_list;
pub mod framebuffer;
pub mod glyph;
pub mod image;
pub mod svg;

use banelit_core::css::{InteractionState, cascade, parse_css};
use banelit_core::fx::{Color, Fx};
use banelit_core::html::parse_html;
use banelit_diag::Result;
use banelit_layout::layout_document;

pub use display_list::{
    DisplayItem, DisplayList, build_display_list, build_display_list_for_shell,
    build_display_list_scaled, build_display_list_with_doc, build_display_list_with_scroll,
    rasterize,
};
pub use framebuffer::{ClipRect, Framebuffer};
pub use glyph::{EmbeddedFont, RasterizedGlyph};

/// Render an HTML document string to an RGBA8888 Framebuffer at 1x scale.
pub fn render_html(file: &str, html: &str, width: u32, height: u32) -> Result<Framebuffer> {
    render_html_scaled(file, html, width, height, Fx::ONE)
}

/// Render an HTML document string to an RGBA8888 Framebuffer at `scale` (26.6 fixed-point).
pub fn render_html_scaled(
    file: &str,
    html: &str,
    width: u32,
    height: u32,
    scale: Fx,
) -> Result<Framebuffer> {
    let mut font = EmbeddedFont::new();
    render_html_scaled_with_font(file, html, width, height, scale, &mut font)
}

/// Render an HTML document string with a caller-supplied `EmbeddedFont`.
pub fn render_html_scaled_with_font(
    file: &str,
    html: &str,
    width: u32,
    height: u32,
    scale: Fx,
    font: &mut EmbeddedFont,
) -> Result<Framebuffer> {
    let doc = parse_html(file, html)?;
    let mut sheets = Vec::new();
    for sb in &doc.styles {
        sheets.push(parse_css(file, &sb.css, sb.start_line)?);
    }
    let styles = cascade(&doc, &sheets, &InteractionState::default());
    let mut fb = Framebuffer::new(width, height);
    fb.clear(Color::WHITE);
    let log_w = Fx::from_int(width as i32).div_fx(scale);
    let log_h = Fx::from_int(height as i32).div_fx(scale);
    if let Some(root) = layout_document(&doc, &styles, log_w, log_h, font) {
        let dl = build_display_list_with_doc(
            &doc,
            &styles,
            &root,
            &std::collections::BTreeMap::new(),
            scale,
        );
        rasterize(&dl, &mut fb, font);
    }
    Ok(fb)
}
