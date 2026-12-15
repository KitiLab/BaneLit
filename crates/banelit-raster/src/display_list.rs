use std::collections::BTreeMap;
use std::sync::Arc;

use banelit_core::css::{
    BorderStyle, ComputedStyle, Direction, Edges, Overflow, TextDecoration, Visibility,
};
use banelit_core::dom::{Document, NodeId, NodeKind};
use banelit_core::fx::{Color, Fx};
use banelit_layout::LayoutBox;

use crate::framebuffer::{ClipRect, Framebuffer};
use crate::glyph::EmbeddedFont;
use crate::image::{DecodedImage, blit_image_clipped, decode_image_src};
use crate::svg::{SvgScene, extract_svg_scene, render_svg_clipped};

#[derive(Debug, Clone)]
pub enum DisplayItem {
    FillRect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: Color,
        radius: i32,
    },
    StrokeBorder {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        widths: Edges<i32>,
        color: Color,
    },
    DrawText {
        x: i32,
        y: i32,
        text: String,
        font_size: Fx,
        color: Color,
        rtl: bool,
    },
    DrawImage {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        image: Arc<DecodedImage>,
    },
    DrawSvg {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        scene: SvgScene,
    },
    PushClip(ClipRect),
    PopClip,
}

#[derive(Debug, Clone, Default)]
pub struct DisplayList {
    pub items: Vec<DisplayItem>,
}

fn apply_opacity(mut c: Color, opacity: u8) -> Color {
    if opacity < 255 {
        c.a = ((c.a as u16 * opacity as u16 + 127) / 255) as u8;
    }
    c
}

pub fn build_display_list(styles: &[ComputedStyle], root: &LayoutBox) -> DisplayList {
    build_display_list_with_scroll(styles, root, &BTreeMap::new())
}

pub fn build_display_list_with_scroll(
    styles: &[ComputedStyle],
    root: &LayoutBox,
    scroll_offsets: &BTreeMap<NodeId, i32>,
) -> DisplayList {
    build_display_list_scaled(styles, root, scroll_offsets, Fx::ONE)
}

pub fn build_display_list_scaled(
    styles: &[ComputedStyle],
    root: &LayoutBox,
    scroll_offsets: &BTreeMap<NodeId, i32>,
    scale: Fx,
) -> DisplayList {
    let mut dl = DisplayList::default();
    emit_box(None, styles, root, 0, scroll_offsets, scale, false, &mut dl);
    dl
}

pub fn build_display_list_with_doc(
    doc: &Document,
    styles: &[ComputedStyle],
    root: &LayoutBox,
    scroll_offsets: &BTreeMap<NodeId, i32>,
    scale: Fx,
) -> DisplayList {
    let mut dl = DisplayList::default();
    emit_box(
        Some(doc),
        styles,
        root,
        0,
        scroll_offsets,
        scale,
        false,
        &mut dl,
    );
    dl
}

pub fn build_display_list_for_shell(
    doc: &Document,
    styles: &[ComputedStyle],
    root: &LayoutBox,
    scroll_offsets: &BTreeMap<NodeId, i32>,
    scale: Fx,
) -> DisplayList {
    let mut dl = DisplayList::default();
    emit_box(
        Some(doc),
        styles,
        root,
        0,
        scroll_offsets,
        scale,
        true,
        &mut dl,
    );
    dl
}

#[inline]
fn scale_px(v: Fx, scale: Fx) -> i32 {
    if scale == Fx::ONE {
        v.to_int_round()
    } else {
        v.mul_fx(scale).to_int_round()
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_box(
    doc: Option<&Document>,
    styles: &[ComputedStyle],
    b: &LayoutBox,
    parent_scroll_y: i32,
    scroll_offsets: &BTreeMap<NodeId, i32>,
    scale: Fx,
    skip_form_text: bool,
    dl: &mut DisplayList,
) {
    let style = b.node.map(|id| &styles[id.0]);
    let visible = style
        .map(|s| s.visibility == Visibility::Visible)
        .unwrap_or(true);
    let opacity = style.map(|s| s.opacity).unwrap_or(255);

    let scroll_fx = Fx::from_int(parent_scroll_y);
    let tx = style.map(|s| s.translate_x).unwrap_or(Fx::ZERO);
    let ty = style.map(|s| s.translate_y).unwrap_or(Fx::ZERO);
    let x = scale_px(b.x + tx, scale);
    let y = scale_px(b.y + ty - scroll_fx, scale);
    let w = scale_px(b.width, scale);
    let h = scale_px(b.height, scale);

    if visible && let Some(st) = style {
        if let Some(sh) = st.box_shadow
            && sh.color.a > 0
        {
            let sx = x + scale_px(sh.x - sh.spread, scale);
            let sy = y + scale_px(sh.y - sh.spread, scale);
            let sw = (w + scale_px(sh.spread.mul_int(2), scale)).max(0);
            let sh_h = (h + scale_px(sh.spread.mul_int(2), scale)).max(0);
            let blur_px = scale_px(sh.blur, scale).max(0);
            if blur_px > 0 {
                let outer_alpha = ((sh.color.a as u16) / 3) as u8;
                dl.items.push(DisplayItem::FillRect {
                    x: sx - blur_px / 2,
                    y: sy - blur_px / 2,
                    w: sw + blur_px,
                    h: sh_h + blur_px,
                    color: apply_opacity(
                        Color::rgba(sh.color.r, sh.color.g, sh.color.b, outer_alpha),
                        opacity,
                    ),
                    radius: scale_px(st.border_radius, scale),
                });
            }
            dl.items.push(DisplayItem::FillRect {
                x: sx,
                y: sy,
                w: sw,
                h: sh_h,
                color: apply_opacity(sh.color, opacity),
                radius: scale_px(st.border_radius, scale),
            });
        }
        if st.background_color.a > 0 {
            dl.items.push(DisplayItem::FillRect {
                x,
                y,
                w,
                h,
                color: apply_opacity(st.background_color, opacity),
                radius: scale_px(st.border_radius, scale),
            });
        }
        if st.border_style == BorderStyle::Solid && st.border_color.a > 0 {
            let widths = Edges {
                top: scale_px(st.border_width.top, scale),
                right: scale_px(st.border_width.right, scale),
                bottom: scale_px(st.border_width.bottom, scale),
                left: scale_px(st.border_width.left, scale),
            };
            if widths.top > 0 || widths.right > 0 || widths.bottom > 0 || widths.left > 0 {
                dl.items.push(DisplayItem::StrokeBorder {
                    x,
                    y,
                    w,
                    h,
                    widths,
                    color: apply_opacity(st.border_color, opacity),
                });
            }
        }
    }

    let clipped = style
        .map(|s| matches!(s.overflow, Overflow::Hidden | Overflow::Scroll))
        .unwrap_or(false);
    if clipped {
        dl.items.push(DisplayItem::PushClip(ClipRect {
            x: scale_px(b.content_x(), scale),
            y: scale_px(b.content_y() - scroll_fx, scale),
            w: scale_px(b.content_width(), scale),
            h: scale_px(b.content_height(), scale),
        }));
    }

    let self_scroll = b
        .node
        .and_then(|id| scroll_offsets.get(&id).copied())
        .unwrap_or(0);
    let child_scroll_y = parent_scroll_y + self_scroll;
    let child_scroll_fx = Fx::from_int(child_scroll_y);

    if visible
        && let Some(d) = doc
        && let Some(nid) = b.node
        && let NodeKind::Element(el) = &d.node(nid).kind
    {
        let dx = scale_px(b.content_x() + tx, scale);
        let dy = scale_px(b.content_y() + ty - scroll_fx, scale);
        let dw = scale_px(b.content_width(), scale);
        let dh = scale_px(b.content_height(), scale);
        if el.tag == "canvas"
            && let Some(cb) = d.canvases.get(&nid.0)
        {
            dl.items.push(DisplayItem::DrawImage {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                image: std::sync::Arc::new(crate::image::DecodedImage {
                    width: cb.width,
                    height: cb.height,
                    rgba: cb.rgba.clone(),
                }),
            });
        } else if el.tag == "img"
            && let Some(src) = el.attrs.get("src")
            && let Some(image) = decode_image_src(src)
        {
            dl.items.push(DisplayItem::DrawImage {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                image,
            });
        } else if el.tag == "input" && el.attrs.get("type").map(String::as_str) == Some("range") {
            let min = el
                .attrs
                .get("min")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(0.0);
            let max = el
                .attrs
                .get("max")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(100.0);
            let val = el
                .attrs
                .get("value")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or((min + max) * 0.5);
            let t = if (max - min).abs() > f32::EPSILON {
                ((val - min) / (max - min)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track_h = (dh / 4).max(4);
            let track_y = dy + (dh - track_h) / 2;
            dl.items.push(DisplayItem::FillRect {
                x: dx,
                y: track_y,
                w: dw,
                h: track_h,
                color: apply_opacity(Color::rgba(203, 213, 225, 255), opacity),
                radius: track_h / 2,
            });
            let knob = dh.clamp(10, 18);
            let kx = dx + (((dw - knob).max(0) as f32) * t).round() as i32;
            let ky = dy + (dh - knob) / 2;
            dl.items.push(DisplayItem::FillRect {
                x: kx,
                y: ky,
                w: knob,
                h: knob,
                color: apply_opacity(Color::rgba(37, 99, 235, 255), opacity),
                radius: knob / 2,
            });
        } else if el.tag == "input"
            && matches!(
                el.attrs.get("type").map(String::as_str),
                Some("checkbox" | "radio")
            )
        {
            let is_radio = el.attrs.get("type").map(String::as_str) == Some("radio");
            let checked = el.attrs.contains_key("checked");
            let bg = if checked {
                Color::rgba(37, 99, 235, 255)
            } else {
                Color::rgba(255, 255, 255, 255)
            };
            let bw = scale_px(Fx::ONE, scale).max(1);
            let rad = if is_radio {
                dw.min(dh) / 2
            } else {
                scale_px(Fx::from_int(3), scale)
            };
            dl.items.push(DisplayItem::FillRect {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                color: apply_opacity(bg, opacity),
                radius: rad,
            });
            dl.items.push(DisplayItem::StrokeBorder {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                widths: Edges::all(bw),
                color: apply_opacity(
                    if checked {
                        Color::rgba(37, 99, 235, 255)
                    } else {
                        Color::rgba(100, 116, 139, 255)
                    },
                    opacity,
                ),
            });
            if checked && dw >= 6 && dh >= 6 {
                let pad = (dw / 4).max(2);
                dl.items.push(DisplayItem::FillRect {
                    x: dx + pad,
                    y: dy + pad,
                    w: (dw - pad * 2).max(2),
                    h: (dh - pad * 2).max(2),
                    color: apply_opacity(Color::rgba(255, 255, 255, 255), opacity),
                    radius: if is_radio { (dw - pad * 2) / 2 } else { 1 },
                });
            }
        } else if el.tag == "select" {
            let bw = scale_px(Fx::ONE, scale).max(1);
            let rad = scale_px(Fx::from_int(4), scale);
            dl.items.push(DisplayItem::FillRect {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                color: apply_opacity(Color::rgba(255, 255, 255, 255), opacity),
                radius: rad,
            });
            dl.items.push(DisplayItem::StrokeBorder {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                widths: Edges::all(bw),
                color: apply_opacity(Color::rgba(148, 163, 184, 255), opacity),
            });
            let sel_label = select_display_label(d, nid);
            let fs = style
                .map(|s| s.font_size)
                .unwrap_or_else(|| Fx::from_int(14));
            let fs_scaled = if scale == Fx::ONE {
                fs
            } else {
                fs.mul_fx(scale)
            };
            let text_col = style
                .map(|s| s.color)
                .unwrap_or_else(|| Color::rgba(15, 23, 42, 255));
            let pad_x = scale_px(Fx::from_int(8), scale);
            let pad_y = ((dh - fs_scaled.to_int_round()) / 2).max(2);
            if !sel_label.is_empty() {
                dl.items.push(DisplayItem::DrawText {
                    x: dx + pad_x,
                    y: dy + pad_y,
                    text: sel_label,
                    font_size: fs_scaled,
                    color: apply_opacity(text_col, opacity),
                    rtl: false,
                });
            }
            dl.items.push(DisplayItem::DrawText {
                x: (dx + dw - pad_x - scale_px(Fx::from_int(10), scale)).max(dx),
                y: dy + pad_y,
                text: "v".to_string(),
                font_size: fs_scaled,
                color: apply_opacity(Color::rgba(100, 116, 139, 255), opacity),
                rtl: false,
            });
        } else if el.tag == "textarea"
            || (el.tag == "input"
                && !matches!(
                    el.attrs.get("type").map(String::as_str),
                    Some("range" | "checkbox" | "radio" | "file")
                ))
        {
            let bw = scale_px(Fx::ONE, scale).max(1);
            let rad = scale_px(Fx::from_int(4), scale);
            if style.is_none_or(|s| s.background_color.a == 0) {
                dl.items.push(DisplayItem::FillRect {
                    x: dx,
                    y: dy,
                    w: dw,
                    h: dh,
                    color: apply_opacity(Color::rgba(255, 255, 255, 255), opacity),
                    radius: rad,
                });
            }
            if style.is_none_or(|s| s.border_width.top == Fx::ZERO) {
                dl.items.push(DisplayItem::StrokeBorder {
                    x: dx,
                    y: dy,
                    w: dw,
                    h: dh,
                    widths: Edges::all(bw),
                    color: apply_opacity(Color::rgba(148, 163, 184, 255), opacity),
                });
            }
            let raw_val = el.attrs.get("value").cloned().unwrap_or_else(|| {
                if el.tag == "textarea" {
                    d.node(nid)
                        .children
                        .iter()
                        .filter_map(|&cid| match &d.node(cid).kind {
                            NodeKind::Text(t) => Some(t.as_str()),
                            _ => None,
                        })
                        .collect::<String>()
                } else {
                    String::new()
                }
            });
            let is_pw =
                el.tag == "input" && el.attrs.get("type").map(String::as_str) == Some("password");
            let (shown, is_placeholder) = if !raw_val.is_empty() {
                if is_pw {
                    ("•".repeat(raw_val.chars().count()), false)
                } else {
                    (raw_val, false)
                }
            } else if let Some(ph) = el.attrs.get("placeholder") {
                (ph.clone(), true)
            } else {
                (String::new(), false)
            };
            if !skip_form_text && !shown.is_empty() {
                let fs = style
                    .map(|s| s.font_size)
                    .unwrap_or_else(|| Fx::from_int(14));
                let fs_scaled = if scale == Fx::ONE {
                    fs
                } else {
                    fs.mul_fx(scale)
                };
                let text_col = if is_placeholder {
                    Color::rgba(148, 163, 184, 255)
                } else {
                    style
                        .map(|s| s.color)
                        .unwrap_or_else(|| Color::rgba(15, 23, 42, 255))
                };
                let pad_x = scale_px(Fx::from_int(6), scale);
                let pad_y = if el.tag == "textarea" {
                    scale_px(Fx::from_int(6), scale)
                } else {
                    ((dh - fs_scaled.to_int_round()) / 2).max(2)
                };
                dl.items.push(DisplayItem::DrawText {
                    x: dx + pad_x,
                    y: dy + pad_y,
                    text: shown,
                    font_size: fs_scaled,
                    color: apply_opacity(text_col, opacity),
                    rtl: false,
                });
            }
        } else if el.tag == "svg" {
            let scene = extract_svg_scene(
                d,
                nid,
                b.content_width().to_int_round() as f32,
                b.content_height().to_int_round() as f32,
            );
            dl.items.push(DisplayItem::DrawSvg {
                x: dx,
                y: dy,
                w: dw,
                h: dh,
                scene,
            });
        }
    }

    let is_textarea = doc.zip(b.node).is_some_and(
        |(d, nid)| matches!(&d.node(nid).kind, NodeKind::Element(el) if el.tag == "textarea"),
    );
    if visible && !is_textarea {
        for line in &b.lines {
            for run in &line.runs {
                let run_st = &styles[run.node.0];
                if run_st.visibility == Visibility::Visible && run_st.color.a > 0 {
                    let tx = scale_px(run.x, scale);
                    let ty = scale_px(run.y - child_scroll_fx, scale);
                    let fs = if scale == Fx::ONE {
                        run.font_size
                    } else {
                        run.font_size.mul_fx(scale)
                    };
                    let col = apply_opacity(run_st.color, opacity);
                    dl.items.push(DisplayItem::DrawText {
                        x: tx,
                        y: ty,
                        text: run.text.clone(),
                        font_size: fs,
                        color: col,
                        rtl: run_st.direction == Direction::Rtl,
                    });
                    if run_st.text_decoration != TextDecoration::None {
                        let tw = scale_px(run.width, scale).max(1);
                        let th = scale_px(Fx::ONE, scale).max(1);
                        let fs_px = fs.to_int_round();
                        let line_y = match run_st.text_decoration {
                            TextDecoration::Underline => ty + (fs_px * 9) / 10,
                            TextDecoration::LineThrough => ty + (fs_px * 45) / 100,
                            TextDecoration::None => ty,
                        };
                        dl.items.push(DisplayItem::FillRect {
                            x: tx,
                            y: line_y,
                            w: tw,
                            h: th,
                            color: col,
                            radius: 0,
                        });
                    }
                }
            }
        }
    }

    if !is_textarea {
        let mut order: Vec<(i32, usize)> = b
            .children
            .iter()
            .enumerate()
            .map(|(idx, ch)| {
                let z = ch.node.map(|n| styles[n.0].z_index).unwrap_or(0);
                (z, idx)
            })
            .collect();
        order.sort_by_key(|&(z, idx)| (z, idx));
        for (_, idx) in order {
            emit_box(
                doc,
                styles,
                &b.children[idx],
                child_scroll_y,
                scroll_offsets,
                scale,
                skip_form_text,
                dl,
            );
        }
    }

    if clipped {
        dl.items.push(DisplayItem::PopClip);
    }
}

fn select_display_label(
    doc: &banelit_core::dom::Document,
    select_id: banelit_core::dom::NodeId,
) -> String {
    let cur_val = doc.get_attribute(select_id, "value");
    let mut first_label = None;
    for &cid in &doc.node(select_id).children {
        if let NodeKind::Element(opt) = &doc.node(cid).kind
            && opt.tag == "option"
        {
            let mut label = String::new();
            for &tc in &doc.node(cid).children {
                if let NodeKind::Text(t) = &doc.node(tc).kind {
                    label.push_str(t);
                }
            }
            let opt_val = opt.attrs.get("value").map(String::as_str).unwrap_or(&label);
            if first_label.is_none() {
                first_label = Some(label.clone());
            }
            if cur_val.map(|v| v == opt_val).unwrap_or(false) || opt.attrs.contains_key("selected")
            {
                return label;
            }
        }
    }
    first_label.unwrap_or_default()
}

pub fn rasterize(dl: &DisplayList, fb: &mut Framebuffer, font: &mut EmbeddedFont) {
    let full = ClipRect {
        x: 0,
        y: 0,
        w: fb.width as i32,
        h: fb.height as i32,
    };
    let mut clips = vec![full];

    for item in &dl.items {
        let clip = *clips.last().unwrap_or(&full);
        match item {
            DisplayItem::PushClip(r) => {
                clips.push(clip.intersect(*r));
            }
            DisplayItem::PopClip => {
                if clips.len() > 1 {
                    clips.pop();
                }
            }
            DisplayItem::FillRect {
                x,
                y,
                w,
                h,
                color,
                radius,
            } => {
                fb.fill_rounded_rect_clipped(*x, *y, *w, *h, *radius, *color, clip);
            }
            DisplayItem::StrokeBorder {
                x,
                y,
                w,
                h,
                widths,
                color,
            } => {
                fb.fill_rect_clipped(*x, *y, *w, widths.top, *color, clip);
                fb.fill_rect_clipped(*x, *y + *h - widths.bottom, *w, widths.bottom, *color, clip);
                fb.fill_rect_clipped(*x, *y, widths.left, *h, *color, clip);
                fb.fill_rect_clipped(*x + *w - widths.right, *y, widths.right, *h, *color, clip);
            }
            DisplayItem::DrawText {
                x,
                y,
                text,
                font_size,
                color,
                rtl,
            } => {
                let baseline_y = *y + font.ascender_px(*font_size);
                let mut pen_x = Fx::from_int(*x);
                let shaped = font.shape_text_dir(text, *font_size, *rtl);
                for sg in shaped {
                    let g = font.rasterize_glyph_id(sg.font_idx, sg.gid, *font_size);
                    let gx0 = pen_x.to_int_round() + sg.x_offset + g.bearing_x;
                    let gy0 = baseline_y - sg.y_offset - g.bearing_y;
                    for row in 0..g.height {
                        let py = gy0 + row;
                        if py < clip.y || py >= clip.y + clip.h {
                            continue;
                        }
                        for col in 0..g.width {
                            let px = gx0 + col;
                            if px < clip.x || px >= clip.x + clip.w {
                                continue;
                            }
                            let cov = g.alpha[(row * g.width + col) as usize];
                            if cov > 0 {
                                fb.blend_pixel(px, py, *color, cov);
                            }
                        }
                    }
                    pen_x += sg.x_advance;
                }
            }
            DisplayItem::DrawImage { x, y, w, h, image } => {
                blit_image_clipped(fb, image, *x, *y, *w, *h, clip);
            }
            DisplayItem::DrawSvg { x, y, w, h, scene } => {
                render_svg_clipped(fb, scene, *x, *y, *w, *h, clip);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banelit_core::css::{InteractionState, cascade};
    use banelit_core::html::parse_html;
    use banelit_layout::layout_document;

    #[test]
    fn shell_display_list_skips_input_and_textarea_text_to_prevent_double_paint() {
        let html = r#"<html><body>
            <input id="i" value="Alpha" />
            <textarea id="t">Beta</textarea>
            <select id="s"><option value="rust">rust</option></select>
        </body></html>"#;
        let doc = parse_html("test.html", html).unwrap();
        let font = EmbeddedFont::new();
        let styles = cascade(&doc, &[], &InteractionState::default());
        let root =
            layout_document(&doc, &styles, Fx::from_int(800), Fx::from_int(600), &font).unwrap();
        let empty = BTreeMap::new();

        let headless_dl = build_display_list_with_doc(&doc, &styles, &root, &empty, Fx::ONE);
        let shell_dl = build_display_list_for_shell(&doc, &styles, &root, &empty, Fx::ONE);

        let texts = |dl: &DisplayList| -> Vec<String> {
            dl.items
                .iter()
                .filter_map(|it| match it {
                    DisplayItem::DrawText { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(texts(&headless_dl), vec!["Alpha", "Beta", "rust", "v"]);
        assert_eq!(texts(&shell_dl), vec!["rust", "v"]);
    }
}
