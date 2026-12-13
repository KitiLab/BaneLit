pub mod display_list;
pub mod framebuffer;
pub mod glyph;

use banelit_core::css::{InteractionState, cascade, parse_css};
use banelit_core::fx::{Color, Fx};
use banelit_core::html::parse_html;
use banelit_diag::Result;
use banelit_layout::layout_document;

pub use display_list::{
    DisplayItem, DisplayList, build_display_list, build_display_list_scaled,
    build_display_list_with_scroll, rasterize,
};
pub use framebuffer::{ClipRect, Framebuffer};
pub use glyph::{EmbeddedFont, RasterizedGlyph};

/// Render an HTML document string to an RGBA8888 Framebuffer.
pub fn render_html(file: &str, html: &str, width: u32, height: u32) -> Result<Framebuffer> {
    let doc = parse_html(file, html)?;
    let mut sheets = Vec::new();
    for sb in &doc.styles {
        sheets.push(parse_css(file, &sb.css, sb.start_line)?);
    }
    let styles = cascade(&doc, &sheets, &InteractionState::default());
    let mut font = EmbeddedFont::new();
    let mut fb = Framebuffer::new(width, height);
    fb.clear(Color::WHITE);
    if let Some(root) = layout_document(
        &doc,
        &styles,
        Fx::from_int(width as i32),
        Fx::from_int(height as i32),
        &font,
    ) {
        let dl = build_display_list(&styles, &root);
        rasterize(&dl, &mut fb, &mut font);
    }
    Ok(fb)
}
