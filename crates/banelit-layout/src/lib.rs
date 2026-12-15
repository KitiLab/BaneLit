use banelit_core::css::{
    AlignItems, BoxSizing, ComputedStyle, Direction, Display, Edges, FlexDirection, FlexWrap,
    FontWeight, GridTrack, JustifyContent, MarginValue, Position, SizeValue, TextAlign,
};
use banelit_core::dom::{Document, NodeId, NodeKind};
use banelit_core::fx::Fx;

/// Font metrics interface (M1 uses deterministic fixed metrics; M2 plugs in TTF glyph advances).
pub trait TextMeasurer {
    fn measure_text(&self, text: &str, font_size: Fx, weight: FontWeight) -> Fx;
    fn line_height(&self, font_size: Fx, specified: Option<Fx>) -> Fx;
}

/// Deterministic fixed-point measurer: char advance = font_size / 2, line-height = font_size * 5 / 4.
#[derive(Debug, Clone, Copy, Default)]
pub struct FixedMeasurer;

impl TextMeasurer for FixedMeasurer {
    fn measure_text(&self, text: &str, font_size: Fx, _weight: FontWeight) -> Fx {
        let chars = text.chars().count() as i32;
        font_size.div_int(2).mul_int(chars)
    }

    fn line_height(&self, font_size: Fx, specified: Option<Fx>) -> Fx {
        specified.unwrap_or_else(|| font_size.mul_int(5).div_int(4))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    Block,
    Flex,
    AnonBlock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub node: NodeId,
    pub text: String,
    pub x: Fx,
    pub y: Fx,
    pub width: Fx,
    pub font_size: Fx,
    pub weight: FontWeight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineBox {
    pub x: Fx,
    pub y: Fx,
    pub width: Fx,
    pub height: Fx,
    pub runs: Vec<TextRun>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutBox {
    pub node: Option<NodeId>,
    pub label: String,
    pub kind: BoxKind,
    /// Absolute border-box coordinates in 26.6 fixed-point.
    pub x: Fx,
    pub y: Fx,
    pub width: Fx,
    pub height: Fx,
    pub padding: Edges<Fx>,
    pub border: Edges<Fx>,
    pub margin: Edges<Fx>,
    pub lines: Vec<LineBox>,
    pub children: Vec<LayoutBox>,
}

impl LayoutBox {
    pub fn content_x(&self) -> Fx {
        self.x + self.border.left + self.padding.left
    }

    pub fn content_y(&self) -> Fx {
        self.y + self.border.top + self.padding.top
    }

    pub fn content_width(&self) -> Fx {
        (self.width - self.border.left - self.border.right - self.padding.left - self.padding.right)
            .max(Fx::ZERO)
    }

    pub fn content_height(&self) -> Fx {
        (self.height
            - self.border.top
            - self.border.bottom
            - self.padding.top
            - self.padding.bottom)
            .max(Fx::ZERO)
    }
}

std::thread_local! {
    static VIEWPORT_SIZE: std::cell::Cell<(Fx, Fx)> = const { std::cell::Cell::new((Fx::ZERO, Fx::ZERO)) };
}

/// Lay out the document's `<body>` (or root) within `viewport_w` x `viewport_h`.
pub fn layout_document(
    doc: &Document,
    styles: &[ComputedStyle],
    viewport_w: Fx,
    viewport_h: Fx,
    measurer: &dyn TextMeasurer,
) -> Option<LayoutBox> {
    VIEWPORT_SIZE.with(|c| c.set((viewport_w, viewport_h)));
    let target = doc.body().unwrap_or(doc.root);
    layout_node(
        doc,
        styles,
        target,
        Fx::ZERO,
        Fx::ZERO,
        viewport_w,
        Some(viewport_h),
        None,
        None,
        measurer,
    )
}

fn resolve_size(val: SizeValue, containing: Option<Fx>) -> Option<Fx> {
    match val {
        SizeValue::Auto => None,
        SizeValue::Px(px) => Some(px),
        SizeValue::Pct(pct) => containing.map(|c| c.mul_fx(pct).div_int(100)),
        SizeValue::Vw(vw) => {
            let vp_w = VIEWPORT_SIZE.with(|c| c.get().0);
            Some(vp_w.mul_fx(vw).div_int(100))
        }
        SizeValue::Vh(vh) => {
            let vp_h = VIEWPORT_SIZE.with(|c| c.get().1);
            Some(vp_h.mul_fx(vh).div_int(100))
        }
    }
}

fn resolve_margin(m: MarginValue) -> Fx {
    match m {
        MarginValue::Zero | MarginValue::Auto => Fx::ZERO,
        MarginValue::Px(px) => px,
    }
}

fn clamp_size(v: Fx, min_v: Option<Fx>, max_v: Option<Fx>) -> Fx {
    let mut r = v;
    if let Some(mx) = max_v {
        r = r.min(mx);
    }
    if let Some(mn) = min_v {
        r = r.max(mn);
    }
    r.max(Fx::ZERO)
}

trait StyleExt {
    fn h_pad_border(&self) -> Fx;
    fn v_pad_border(&self) -> Fx;
}

impl StyleExt for ComputedStyle {
    fn h_pad_border(&self) -> Fx {
        self.padding.left + self.padding.right + self.border_width.left + self.border_width.right
    }
    fn v_pad_border(&self) -> Fx {
        self.padding.top + self.padding.bottom + self.border_width.top + self.border_width.bottom
    }
}

fn parse_attr_px(doc: &Document, node_id: NodeId, name: &str) -> Option<Fx> {
    let NodeKind::Element(el) = &doc.node(node_id).kind else {
        return None;
    };
    let raw = el.attrs.get(name)?;
    let trimmed = raw.trim().strip_suffix("px").unwrap_or(raw.trim());
    let val: f32 = trimmed.parse().ok()?;
    if val >= 0.0 {
        Some(Fx::from_raw((val * 64.0).round() as i32))
    } else {
        None
    }
}

fn parse_svg_viewbox_size(doc: &Document, node_id: NodeId) -> Option<(Fx, Fx)> {
    let NodeKind::Element(el) = &doc.node(node_id).kind else {
        return None;
    };
    if el.tag != "svg" {
        return None;
    }
    let vb = el.attrs.get("viewbox")?;
    let nums: Vec<f32> = vb
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some((
            Fx::from_raw((nums[2] * 64.0).round() as i32),
            Fx::from_raw((nums[3] * 64.0).round() as i32),
        ))
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_node(
    doc: &Document,
    styles: &[ComputedStyle],
    node_id: NodeId,
    origin_x: Fx,
    origin_y: Fx,
    avail_w: Fx,
    avail_h: Option<Fx>,
    forced_w: Option<Fx>,
    forced_h: Option<Fx>,
    measurer: &dyn TextMeasurer,
) -> Option<LayoutBox> {
    let style = &styles[node_id.0];
    if style.display == Display::None {
        return None;
    }

    let label = match &doc.node(node_id).kind {
        NodeKind::Document => "document".to_string(),
        NodeKind::Element(el) => el.tag.clone(),
        NodeKind::Text(_) => "#text".to_string(),
    };

    let is_replaced = matches!(label.as_str(), "img" | "svg" | "canvas");
    let is_check_or_radio = matches!(&doc.node(node_id).kind, NodeKind::Element(el) if el.tag == "input" && matches!(el.attrs.get("type").map(String::as_str), Some("checkbox" | "radio")));
    let is_range = matches!(&doc.node(node_id).kind, NodeKind::Element(el) if el.tag == "input" && el.attrs.get("type").map(String::as_str) == Some("range"));
    let is_select = label == "select"
        || matches!(&doc.node(node_id).kind, NodeKind::Element(el) if el.tag == "input" && el.attrs.get("type").map(String::as_str) == Some("file"));
    let is_text_input = matches!(&doc.node(node_id).kind, NodeKind::Element(el) if el.tag == "input" && !matches!(el.attrs.get("type").map(String::as_str), Some("checkbox" | "radio" | "range" | "file")));
    let is_textarea = label == "textarea";

    let padding = style.padding;
    let border = style.border_width;
    let mut margin = Edges {
        top: resolve_margin(style.margin.top),
        right: resolve_margin(style.margin.right),
        bottom: resolve_margin(style.margin.bottom),
        left: resolve_margin(style.margin.left),
    };

    let spec_w = forced_w
        .or_else(|| {
            resolve_size(style.width, Some(avail_w)).map(|w| to_border_box_w_style(w, style))
        })
        .or_else(|| {
            if is_replaced {
                let w = parse_attr_px(doc, node_id, "width")
                    .or_else(|| parse_svg_viewbox_size(doc, node_id).map(|(vw, _)| vw))
                    .unwrap_or_else(|| Fx::from_int(100));
                Some(w + style.h_pad_border())
            } else if is_check_or_radio {
                Some(Fx::from_int(16) + style.h_pad_border())
            } else if is_range {
                Some(Fx::from_int(120) + style.h_pad_border())
            } else if is_select {
                Some(Fx::from_int(140) + style.h_pad_border())
            } else if is_text_input {
                Some(Fx::from_int(180) + style.h_pad_border())
            } else if is_textarea {
                Some(Fx::from_int(240) + style.h_pad_border())
            } else if style.display == Display::InlineBlock {
                let iw = intrinsic_width(doc, styles, node_id, measurer) + style.h_pad_border();
                Some(iw.min(avail_w))
            } else {
                None
            }
        });

    let min_w =
        resolve_size(style.min_width, Some(avail_w)).map(|w| to_border_box_w_style(w, style));
    let max_w = style
        .max_width
        .and_then(|v| resolve_size(v, Some(avail_w)))
        .map(|w| to_border_box_w_style(w, style));

    let border_w = match spec_w {
        Some(w) => {
            let w = clamp_size(w, min_w, max_w);
            // Handle margin: auto horizontal centering when width is definite and not flex-forced
            if forced_w.is_none() {
                let rem = (avail_w - w).max(Fx::ZERO);
                match (style.margin.left, style.margin.right) {
                    (MarginValue::Auto, MarginValue::Auto) => {
                        margin.left = rem.div_int(2);
                        margin.right = rem - margin.left;
                    }
                    (MarginValue::Auto, _) => {
                        margin.left = (rem - margin.right).max(Fx::ZERO);
                    }
                    (_, MarginValue::Auto) => {
                        margin.right = (rem - margin.left).max(Fx::ZERO);
                    }
                    _ => {}
                }
            }
            w
        }
        None => {
            let w = (avail_w - margin.left - margin.right).max(Fx::ZERO);
            clamp_size(w, min_w, max_w)
        }
    };

    let bx = origin_x + margin.left;
    let by = origin_y + margin.top;
    let cx = bx + border.left + padding.left;
    let cy = by + border.top + padding.top;
    let cw = (border_w - style.h_pad_border()).max(Fx::ZERO);

    let spec_h = forced_h
        .or_else(|| resolve_size(style.height, avail_h).map(|h| to_border_box_h_style(h, style)))
        .or_else(|| {
            if is_replaced {
                let h = parse_attr_px(doc, node_id, "height")
                    .or_else(|| parse_svg_viewbox_size(doc, node_id).map(|(_, vh)| vh))
                    .unwrap_or_else(|| Fx::from_int(100));
                Some(h + style.v_pad_border())
            } else if is_check_or_radio {
                Some(Fx::from_int(16) + style.v_pad_border())
            } else if is_range {
                Some(Fx::from_int(20) + style.v_pad_border())
            } else if is_select || is_text_input {
                Some(Fx::from_int(28) + style.v_pad_border())
            } else if is_textarea {
                Some(Fx::from_int(80) + style.v_pad_border())
            } else {
                None
            }
        });
    let ch_hint = spec_h.map(|h| (h - style.v_pad_border()).max(Fx::ZERO));

    let (kind, lines, children, content_h) = if is_replaced {
        (
            BoxKind::Block,
            Vec::new(),
            Vec::new(),
            ch_hint.unwrap_or(Fx::ZERO),
        )
    } else {
        match style.display {
            Display::Flex => {
                let (children, ch) =
                    layout_flex(doc, styles, node_id, cx, cy, cw, ch_hint, measurer);
                (BoxKind::Flex, Vec::new(), children, ch)
            }
            Display::Grid => {
                let (children, ch) =
                    layout_grid(doc, styles, node_id, cx, cy, cw, ch_hint, measurer);
                (BoxKind::Block, Vec::new(), children, ch)
            }
            Display::Table => {
                let (children, ch) =
                    layout_table(doc, styles, node_id, cx, cy, cw, ch_hint, measurer);
                (BoxKind::Block, Vec::new(), children, ch)
            }
            _ => {
                let (lines, children, ch) =
                    layout_block_children(doc, styles, node_id, cx, cy, cw, ch_hint, measurer);
                (BoxKind::Block, lines, children, ch)
            }
        }
    };

    let min_h = resolve_size(style.min_height, avail_h).map(|h| to_border_box_h_style(h, style));
    let max_h = style
        .max_height
        .and_then(|v| resolve_size(v, avail_h))
        .map(|h| to_border_box_h_style(h, style));

    let raw_h = spec_h.unwrap_or_else(|| content_h + style.v_pad_border());
    let border_h = clamp_size(raw_h, min_h, max_h);

    // Lay out out-of-flow (position: absolute | fixed) direct children
    let mut children = children;
    for &cid in &doc.node(node_id).children {
        let cst = &styles[cid.0];
        if cst.display == Display::None
            || !matches!(cst.position, Position::Absolute | Position::Fixed)
        {
            continue;
        }
        let (cb_x, cb_y, cb_w, cb_h) = if cst.position == Position::Fixed {
            (Fx::ZERO, Fx::ZERO, avail_w, avail_h.unwrap_or(border_h))
        } else {
            (cx, cy, cw, (border_h - style.v_pad_border()).max(Fx::ZERO))
        };
        if let Some(mut ab) = layout_node(
            doc,
            styles,
            cid,
            cb_x,
            cb_y,
            cb_w,
            Some(cb_h),
            None,
            None,
            measurer,
        ) {
            let target_x = if let Some(l) = cst.left.and_then(|v| resolve_size(v, Some(cb_w))) {
                cb_x + l
            } else if let Some(r) = cst.right.and_then(|v| resolve_size(v, Some(cb_w))) {
                cb_x + cb_w - r - ab.width
            } else {
                ab.x
            };
            let target_y = if let Some(t) = cst.top.and_then(|v| resolve_size(v, Some(cb_h))) {
                cb_y + t
            } else if let Some(b_off) = cst.bottom.and_then(|v| resolve_size(v, Some(cb_h))) {
                cb_y + cb_h - b_off - ab.height
            } else {
                ab.y
            };
            let (dx, dy) = (target_x - ab.x, target_y - ab.y);
            shift_box(&mut ab, dx, dy);
            children.push(ab);
        }
    }

    let mut out_box = LayoutBox {
        node: Some(node_id),
        label,
        kind,
        x: bx,
        y: by,
        width: border_w,
        height: border_h,
        padding,
        border,
        margin,
        lines,
        children,
    };

    if style.position == Position::Relative {
        let dx = style
            .left
            .and_then(|v| resolve_size(v, Some(avail_w)))
            .or_else(|| {
                style
                    .right
                    .and_then(|v| resolve_size(v, Some(avail_w)).map(|r| -r))
            })
            .unwrap_or(Fx::ZERO);
        let dy = style
            .top
            .and_then(|v| resolve_size(v, avail_h))
            .or_else(|| {
                style
                    .bottom
                    .and_then(|v| resolve_size(v, avail_h).map(|b| -b))
            })
            .unwrap_or(Fx::ZERO);
        if dx != Fx::ZERO || dy != Fx::ZERO {
            shift_box(&mut out_box, dx, dy);
        }
    }

    Some(out_box)
}

fn shift_box(b: &mut LayoutBox, dx: Fx, dy: Fx) {
    b.x += dx;
    b.y += dy;
    for line in &mut b.lines {
        line.y += dy;
        for run in &mut line.runs {
            run.x += dx;
            run.y += dy;
        }
    }
    for ch in &mut b.children {
        shift_box(ch, dx, dy);
    }
}

fn to_border_box_w_style(w: Fx, style: &ComputedStyle) -> Fx {
    match style.box_sizing {
        BoxSizing::BorderBox => w,
        BoxSizing::ContentBox => w + style.h_pad_border(),
    }
}

fn to_border_box_h_style(h: Fx, style: &ComputedStyle) -> Fx {
    match style.box_sizing {
        BoxSizing::BorderBox => h,
        BoxSizing::ContentBox => h + style.v_pad_border(),
    }
}

fn is_inline_node(doc: &Document, styles: &[ComputedStyle], id: NodeId) -> bool {
    match &doc.node(id).kind {
        NodeKind::Text(_) => true,
        NodeKind::Element(el) => {
            styles[id.0].display == Display::Inline
                && !(el.tag == "input"
                    && matches!(
                        el.attrs.get("type").map(String::as_str),
                        Some("range" | "file")
                    ))
        }
        NodeKind::Document => false,
    }
}

struct InlineItem {
    node: NodeId,
    text: String,
    font_size: Fx,
    weight: FontWeight,
    line_height: Option<Fx>,
    is_br: bool,
}

fn collect_inline_items(
    doc: &Document,
    styles: &[ComputedStyle],
    nodes: &[NodeId],
    out: &mut Vec<InlineItem>,
    in_pre: bool,
) {
    for &id in nodes {
        let st = &styles[id.0];
        if st.display == Display::None {
            continue;
        }
        match &doc.node(id).kind {
            NodeKind::Text(t) => {
                if in_pre && t.contains('\n') {
                    for (idx, part) in t.split('\n').enumerate() {
                        if idx > 0 {
                            out.push(InlineItem {
                                node: id,
                                text: String::new(),
                                font_size: st.font_size,
                                weight: st.font_weight,
                                line_height: st.line_height,
                                is_br: true,
                            });
                        }
                        if !part.is_empty() {
                            out.push(InlineItem {
                                node: id,
                                text: part.to_string(),
                                font_size: st.font_size,
                                weight: st.font_weight,
                                line_height: st.line_height,
                                is_br: false,
                            });
                        }
                    }
                } else {
                    out.push(InlineItem {
                        node: id,
                        text: t.clone(),
                        font_size: st.font_size,
                        weight: st.font_weight,
                        line_height: st.line_height,
                        is_br: false,
                    });
                }
            }
            NodeKind::Element(el) => {
                if el.tag == "br" {
                    out.push(InlineItem {
                        node: id,
                        text: String::new(),
                        font_size: st.font_size,
                        weight: st.font_weight,
                        line_height: st.line_height,
                        is_br: true,
                    });
                } else {
                    let children = &doc.node(id).children;
                    collect_inline_items(doc, styles, children, out, in_pre || el.tag == "pre");
                }
            }
            NodeKind::Document => {}
        }
    }
}

fn is_cjk_break_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x3000..=0x303F
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF
    )
}

fn layout_inline_runs(
    items: &[InlineItem],
    cx: Fx,
    cy: Fx,
    cw: Fx,
    text_align: TextAlign,
    measurer: &dyn TextMeasurer,
) -> (Vec<LineBox>, Fx) {
    // Tokenize into words and explicit newlines, collapsing whitespace
    #[derive(Clone)]
    struct Word {
        node: NodeId,
        text: String,
        font_size: Fx,
        weight: FontWeight,
        line_height: Fx,
        newline: bool,
        space_before: bool,
    }

    let mut words: Vec<Word> = Vec::new();
    let mut pending_space = false;

    for item in items {
        let lh = measurer.line_height(item.font_size, item.line_height);
        if item.is_br {
            words.push(Word {
                node: item.node,
                text: String::new(),
                font_size: item.font_size,
                weight: item.weight,
                line_height: lh,
                newline: true,
                space_before: false,
            });
            pending_space = false;
            continue;
        }
        let mut chars = item.text.chars().peekable();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() {
                pending_space = true;
                chars.next();
            } else if is_cjk_break_char(c) {
                chars.next();
                words.push(Word {
                    node: item.node,
                    text: c.to_string(),
                    font_size: item.font_size,
                    weight: item.weight,
                    line_height: lh,
                    newline: false,
                    space_before: pending_space,
                });
                pending_space = false;
            } else {
                let mut w = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || is_cjk_break_char(ch) {
                        break;
                    }
                    w.push(ch);
                    chars.next();
                }
                words.push(Word {
                    node: item.node,
                    text: w,
                    font_size: item.font_size,
                    weight: item.weight,
                    line_height: lh,
                    newline: false,
                    space_before: pending_space,
                });
                pending_space = false;
            }
        }
    }

    if words.is_empty() {
        return (Vec::new(), Fx::ZERO);
    }

    let mut lines: Vec<LineBox> = Vec::new();
    let mut cur_runs: Vec<TextRun> = Vec::new();
    let mut cur_w = Fx::ZERO;
    let mut cur_lh = Fx::ZERO;
    let mut cur_y = cy;

    let flush_line = |runs: &mut Vec<TextRun>, w: Fx, lh: Fx, y: Fx, lines: &mut Vec<LineBox>| {
        if runs.is_empty() && lh == Fx::ZERO {
            return;
        }
        let offset = match text_align {
            TextAlign::Left => Fx::ZERO,
            TextAlign::Center => (cw - w).max(Fx::ZERO).div_int(2),
            TextAlign::Right => (cw - w).max(Fx::ZERO),
        };
        for r in runs.iter_mut() {
            r.x += offset;
        }
        lines.push(LineBox {
            x: cx + offset,
            y,
            width: w,
            height: lh,
            runs: std::mem::take(runs),
        });
    };

    for w in words {
        if w.newline {
            let lh = cur_lh.max(w.line_height);
            flush_line(&mut cur_runs, cur_w, lh, cur_y, &mut lines);
            cur_y += lh;
            cur_w = Fx::ZERO;
            cur_lh = Fx::ZERO;
            continue;
        }
        let word_w = measurer.measure_text(&w.text, w.font_size, w.weight);
        let space_w = if !cur_runs.is_empty() && w.space_before {
            measurer.measure_text(" ", w.font_size, w.weight)
        } else {
            Fx::ZERO
        };

        if !cur_runs.is_empty() && cur_w + space_w + word_w > cw && cw > Fx::ZERO {
            flush_line(&mut cur_runs, cur_w, cur_lh, cur_y, &mut lines);
            cur_y += cur_lh;
            cur_w = Fx::ZERO;
            cur_lh = Fx::ZERO;
        }

        let need_space = !cur_runs.is_empty() && w.space_before;
        let prefix = if need_space { " " } else { "" };
        let piece = format!("{prefix}{}", w.text);
        let piece_w = measurer.measure_text(&piece, w.font_size, w.weight);

        if let Some(last) = cur_runs.last_mut()
            && last.node == w.node
            && last.font_size == w.font_size
            && last.weight == w.weight
        {
            last.text.push_str(&piece);
            last.width += piece_w;
        } else {
            cur_runs.push(TextRun {
                node: w.node,
                text: piece,
                x: cx + cur_w,
                y: cur_y,
                width: piece_w,
                font_size: w.font_size,
                weight: w.weight,
            });
        }
        cur_w += piece_w;
        cur_lh = cur_lh.max(w.line_height);
    }

    if !cur_runs.is_empty() {
        flush_line(&mut cur_runs, cur_w, cur_lh, cur_y, &mut lines);
        cur_y += cur_lh;
    }

    (lines, cur_y - cy)
}

#[allow(clippy::too_many_arguments)]
fn effective_text_align(st: &ComputedStyle) -> TextAlign {
    if st.direction == Direction::Rtl && st.text_align == TextAlign::Left {
        TextAlign::Right
    } else {
        st.text_align
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_block_children(
    doc: &Document,
    styles: &[ComputedStyle],
    node_id: NodeId,
    cx: Fx,
    cy: Fx,
    cw: Fx,
    ch_hint: Option<Fx>,
    measurer: &dyn TextMeasurer,
) -> (Vec<LineBox>, Vec<LayoutBox>, Fx) {
    let raw_children = &doc.node(node_id).children;
    let visible: Vec<NodeId> = raw_children
        .iter()
        .copied()
        .filter(|&id| {
            styles[id.0].display != Display::None
                && !matches!(styles[id.0].position, Position::Absolute | Position::Fixed)
        })
        .collect();

    if visible.is_empty() {
        return (Vec::new(), Vec::new(), Fx::ZERO);
    }

    let in_pre = matches!(&doc.node(node_id).kind, NodeKind::Element(el) if el.tag == "pre");
    let all_inline = visible.iter().all(|&id| is_inline_node(doc, styles, id));
    if all_inline {
        let mut items = Vec::new();
        collect_inline_items(doc, styles, &visible, &mut items, in_pre);
        let (lines, h) = layout_inline_runs(
            &items,
            cx,
            cy,
            cw,
            effective_text_align(&styles[node_id.0]),
            measurer,
        );
        return (lines, Vec::new(), h);
    }

    let mut boxes = Vec::new();
    let mut cur_y = cy;
    let mut prev_mb = Fx::ZERO;
    let mut i = 0;

    while i < visible.len() {
        if is_inline_node(doc, styles, visible[i]) {
            let start = i;
            while i < visible.len() && is_inline_node(doc, styles, visible[i]) {
                i += 1;
            }
            let mut items = Vec::new();
            collect_inline_items(doc, styles, &visible[start..i], &mut items, in_pre);
            let (lines, h) = layout_inline_runs(
                &items,
                cx,
                cur_y,
                cw,
                effective_text_align(&styles[node_id.0]),
                measurer,
            );
            if !lines.is_empty() {
                boxes.push(LayoutBox {
                    node: None,
                    label: "#anon".to_string(),
                    kind: BoxKind::AnonBlock,
                    x: cx,
                    y: cur_y,
                    width: cw,
                    height: h,
                    padding: Edges::all(Fx::ZERO),
                    border: Edges::all(Fx::ZERO),
                    margin: Edges::all(Fx::ZERO),
                    lines,
                    children: Vec::new(),
                });
                cur_y += h;
                prev_mb = Fx::ZERO;
            }
        } else if styles[visible[i].0].display == Display::InlineBlock {
            let mut row_x = cx;
            let mut row_h = Fx::ZERO;
            while i < visible.len() && styles[visible[i].0].display == Display::InlineBlock {
                let child_id = visible[i];
                i += 1;
                if let Some(mut child_box) = layout_node(
                    doc, styles, child_id, row_x, cur_y, cw, ch_hint, None, None, measurer,
                ) {
                    let full_w = child_box.width + child_box.margin.left + child_box.margin.right;
                    if row_x > cx && row_x + full_w > cx + cw {
                        cur_y += row_h;
                        row_x = cx;
                        row_h = Fx::ZERO;
                        let dx = row_x - (child_box.x - child_box.margin.left);
                        let dy = cur_y - (child_box.y - child_box.margin.top);
                        shift_box(&mut child_box, dx, dy);
                    }
                    row_x += full_w;
                    row_h = row_h
                        .max(child_box.height + child_box.margin.top + child_box.margin.bottom);
                    boxes.push(child_box);
                }
            }
            cur_y += row_h;
            prev_mb = Fx::ZERO;
        } else {
            let child_id = visible[i];
            i += 1;
            let child_mt = resolve_margin(styles[child_id.0].margin.top);
            let collapsed = prev_mb.max(child_mt);
            let place_y = cur_y - prev_mb + collapsed - child_mt;
            if let Some(child_box) = layout_node(
                doc, styles, child_id, cx, place_y, cw, ch_hint, None, None, measurer,
            ) {
                cur_y = child_box.y + child_box.height + child_box.margin.bottom;
                prev_mb = child_box.margin.bottom;
                boxes.push(child_box);
            }
        }
    }

    (Vec::new(), boxes, (cur_y - cy).max(Fx::ZERO))
}

#[allow(clippy::too_many_arguments)]
fn layout_flex(
    doc: &Document,
    styles: &[ComputedStyle],
    node_id: NodeId,
    cx: Fx,
    cy: Fx,
    cw: Fx,
    ch_hint: Option<Fx>,
    measurer: &dyn TextMeasurer,
) -> (Vec<LayoutBox>, Fx) {
    let container_style = &styles[node_id.0];
    let is_row = container_style.flex_direction == FlexDirection::Row;
    let gap = container_style.gap;

    let items: Vec<NodeId> = doc
        .node(node_id)
        .children
        .iter()
        .copied()
        .filter(|&id| {
            styles[id.0].display != Display::None
                && !matches!(styles[id.0].position, Position::Absolute | Position::Fixed)
                && match &doc.node(id).kind {
                    NodeKind::Text(t) => !t.trim().is_empty(),
                    _ => true,
                }
        })
        .collect();

    if items.is_empty() {
        return (Vec::new(), Fx::ZERO);
    }

    let container_main = if is_row { Some(cw) } else { ch_hint };

    // Measure base main size for each item
    struct FlexItem {
        id: NodeId,
        base_main: Fx,
        grow: Fx,
        shrink: Fx,
        margin_main_start: Fx,
        margin_main_end: Fx,
        margin_cross_start: Fx,
        margin_cross_end: Fx,
    }

    let mut flex_items = Vec::with_capacity(items.len());
    let mut sum_base_and_margins = Fx::ZERO;

    for &id in &items {
        let st = &styles[id.0];
        let (m_ms, m_me, m_cs, m_ce) = if is_row {
            (
                resolve_margin(st.margin.left),
                resolve_margin(st.margin.right),
                resolve_margin(st.margin.top),
                resolve_margin(st.margin.bottom),
            )
        } else {
            (
                resolve_margin(st.margin.top),
                resolve_margin(st.margin.bottom),
                resolve_margin(st.margin.left),
                resolve_margin(st.margin.right),
            )
        };

        let basis = match st.flex_basis {
            SizeValue::Auto => {
                if is_row {
                    resolve_size(st.width, Some(cw)).map(|w| to_border_box_w_style(w, st))
                } else {
                    resolve_size(st.height, ch_hint).map(|h| to_border_box_h_style(h, st))
                }
            }
            other => resolve_size(other, container_main).map(|v| {
                if is_row {
                    to_border_box_w_style(v, st)
                } else {
                    to_border_box_h_style(v, st)
                }
            }),
        };

        let base_main = match basis {
            Some(b) => b,
            None => {
                // Intrinsic probe
                if is_row {
                    // Measure text width if simple inline/text
                    let intrinsic = intrinsic_width(doc, styles, id, measurer);
                    intrinsic + st.h_pad_border()
                } else {
                    layout_node(doc, styles, id, cx, cy, cw, ch_hint, None, None, measurer)
                        .map(|b| b.height)
                        .unwrap_or(Fx::ZERO)
                }
            }
        };

        sum_base_and_margins += base_main + m_ms + m_me;
        flex_items.push(FlexItem {
            id,
            base_main,
            grow: st.flex_grow,
            shrink: st.flex_shrink,
            margin_main_start: m_ms,
            margin_main_end: m_me,
            margin_cross_start: m_cs,
            margin_cross_end: m_ce,
        });
    }

    if is_row && container_style.flex_wrap == FlexWrap::Wrap {
        let mut out = Vec::with_capacity(flex_items.len());
        let mut line_y = cy;
        let mut idx = 0usize;
        while idx < flex_items.len() {
            let mut line_x = Fx::ZERO;
            let mut line_h = Fx::ZERO;
            let start = idx;
            while idx < flex_items.len() {
                let it = &flex_items[idx];
                let need = it.base_main + it.margin_main_start + it.margin_main_end;
                let extra_gap = if idx > start { gap } else { Fx::ZERO };
                if idx > start && line_x + extra_gap + need > cw {
                    break;
                }
                line_x += extra_gap + need;
                idx += 1;
            }
            let mut cur_x = cx;
            for (li, it) in flex_items[start..idx].iter().enumerate() {
                if li > 0 {
                    cur_x += gap;
                }
                let b = layout_node(
                    doc,
                    styles,
                    it.id,
                    cur_x,
                    line_y,
                    cw,
                    ch_hint,
                    Some(it.base_main),
                    None,
                    measurer,
                )
                .expect("filtered none");
                cur_x += b.width + it.margin_main_start + it.margin_main_end;
                line_h = line_h.max(b.height + it.margin_cross_start + it.margin_cross_end);
                out.push(b);
            }
            line_y += line_h + gap;
        }
        let total_h = if out.is_empty() {
            Fx::ZERO
        } else {
            (line_y - cy - gap).max(Fx::ZERO)
        };
        return (out, total_h);
    }

    let total_gap = gap.mul_int((flex_items.len() as i32 - 1).max(0));
    let mut resolved_main: Vec<Fx> = flex_items.iter().map(|it| it.base_main).collect();

    if let Some(c_main) = container_main {
        let free = c_main - sum_base_and_margins - total_gap;
        if free > Fx::ZERO {
            let total_grow: i64 = flex_items.iter().map(|it| it.grow.raw() as i64).sum();
            if total_grow > 0 {
                for (i, it) in flex_items.iter().enumerate() {
                    let add = ((free.raw() as i64 * it.grow.raw() as i64) / total_grow) as i32;
                    resolved_main[i] += Fx::from_raw(add);
                }
            }
        } else if free < Fx::ZERO {
            let deficit = -free;
            let total_shrink: i64 = flex_items
                .iter()
                .map(|it| it.shrink.raw() as i64 * it.base_main.raw().max(1) as i64)
                .sum();
            if total_shrink > 0 {
                for (i, it) in flex_items.iter().enumerate() {
                    let weight = it.shrink.raw() as i64 * it.base_main.raw().max(1) as i64;
                    let sub = ((deficit.raw() as i64 * weight) / total_shrink) as i32;
                    resolved_main[i] = (resolved_main[i] - Fx::from_raw(sub)).max(Fx::ZERO);
                }
            }
        }
    }

    // First pass layout at resolved main size to determine cross sizes
    let mut prelim: Vec<LayoutBox> = Vec::with_capacity(flex_items.len());
    let mut max_cross = Fx::ZERO;
    for (i, it) in flex_items.iter().enumerate() {
        let (fw, fh) = if is_row {
            (Some(resolved_main[i]), None)
        } else {
            (None, Some(resolved_main[i]))
        };
        let b = layout_node(doc, styles, it.id, cx, cy, cw, ch_hint, fw, fh, measurer)
            .expect("filtered none");
        let cross = if is_row {
            b.height + it.margin_cross_start + it.margin_cross_end
        } else {
            b.width + it.margin_cross_start + it.margin_cross_end
        };
        max_cross = max_cross.max(cross);
        prelim.push(b);
    }

    let container_cross = if is_row {
        ch_hint.unwrap_or(max_cross)
    } else {
        cw
    };

    // Main axis positioning (justify-content)
    let used_main: Fx = flex_items
        .iter()
        .enumerate()
        .map(|(i, it)| resolved_main[i] + it.margin_main_start + it.margin_main_end)
        .fold(Fx::ZERO, |a, b| a + b)
        + total_gap;

    let free_after = container_main
        .map(|cm| (cm - used_main).max(Fx::ZERO))
        .unwrap_or(Fx::ZERO);
    let (mut main_cursor, between_extra) = match container_style.justify_content {
        JustifyContent::FlexStart => (Fx::ZERO, Fx::ZERO),
        JustifyContent::Center => (free_after.div_int(2), Fx::ZERO),
        JustifyContent::FlexEnd => (free_after, Fx::ZERO),
        JustifyContent::SpaceBetween => {
            if flex_items.len() > 1 {
                (Fx::ZERO, free_after.div_int((flex_items.len() - 1) as i32))
            } else {
                (Fx::ZERO, Fx::ZERO)
            }
        }
    };

    let mut out = Vec::with_capacity(flex_items.len());
    for (i, it) in flex_items.iter().enumerate() {
        let item_cross = if is_row {
            prelim[i].height
        } else {
            prelim[i].width
        };
        let avail_cross =
            (container_cross - it.margin_cross_start - it.margin_cross_end).max(Fx::ZERO);

        let (cross_offset, stretched_cross) = match container_style.align_items {
            AlignItems::Stretch => {
                let st = &styles[it.id.0];
                let has_explicit = if is_row {
                    !matches!(st.height, SizeValue::Auto)
                } else {
                    !matches!(st.width, SizeValue::Auto)
                };
                if has_explicit {
                    (Fx::ZERO, None)
                } else {
                    (Fx::ZERO, Some(avail_cross))
                }
            }
            AlignItems::FlexStart => (Fx::ZERO, None),
            AlignItems::Center => ((avail_cross - item_cross).max(Fx::ZERO).div_int(2), None),
            AlignItems::FlexEnd => ((avail_cross - item_cross).max(Fx::ZERO), None),
        };

        let (ix, iy, fw, fh) = if is_row {
            (
                cx + main_cursor,
                cy + cross_offset,
                Some(resolved_main[i]),
                stretched_cross,
            )
        } else {
            (
                cx + cross_offset,
                cy + main_cursor,
                stretched_cross,
                Some(resolved_main[i]),
            )
        };

        let final_box = layout_node(doc, styles, it.id, ix, iy, cw, ch_hint, fw, fh, measurer)
            .expect("filtered none");
        main_cursor +=
            resolved_main[i] + it.margin_main_start + it.margin_main_end + gap + between_extra;
        out.push(final_box);
    }

    let content_h = if is_row {
        max_cross
    } else {
        (main_cursor - gap - between_extra).max(Fx::ZERO)
    };

    (out, content_h)
}

fn intrinsic_width(
    doc: &Document,
    styles: &[ComputedStyle],
    id: NodeId,
    measurer: &dyn TextMeasurer,
) -> Fx {
    match &doc.node(id).kind {
        NodeKind::Text(t) => {
            let st = &styles[id.0];
            measurer.measure_text(t.trim(), st.font_size, st.font_weight)
        }
        NodeKind::Element(el) => {
            if el.tag == "input"
                && matches!(
                    el.attrs.get("type").map(String::as_str),
                    Some("checkbox" | "radio")
                )
            {
                return Fx::from_int(16);
            }
            if el.tag == "select" {
                return Fx::from_int(140);
            }
            if el.tag == "textarea" {
                return Fx::from_int(240);
            }
            if el.tag == "input" {
                return match el.attrs.get("type").map(String::as_str) {
                    Some("range") => Fx::from_int(120),
                    Some("file") => Fx::from_int(140),
                    _ => Fx::from_int(180),
                };
            }
            let children = &doc.node(id).children;
            let mut sum = Fx::ZERO;
            let mut count = 0i32;
            for &c in children {
                let w = intrinsic_width(doc, styles, c, measurer);
                if w > Fx::ZERO {
                    sum += w + styles[c.0].h_pad_border();
                    count += 1;
                }
            }
            if styles[id.0].display == Display::Flex && count > 1 {
                sum += styles[id.0].gap.mul_int(count - 1);
            }
            sum
        }
        NodeKind::Document => Fx::ZERO,
    }
}

/// Deterministic text dump of a layout tree for golden/fixture testing.
pub fn dump_layout(root: &LayoutBox) -> String {
    let mut out = String::new();
    dump_rec(root, 0, &mut out);
    out
}

fn dump_rec(b: &LayoutBox, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    out.push_str(&format!(
        "{indent}{} x={} y={} w={} h={}\n",
        b.label, b.x, b.y, b.width, b.height
    ));
    for line in &b.lines {
        let text: String = line.runs.iter().map(|r| r.text.as_str()).collect();
        out.push_str(&format!(
            "{indent}  line x={} y={} w={} h={} \"{}\"\n",
            line.x, line.y, line.width, line.height, text
        ));
    }
    for c in &b.children {
        dump_rec(c, depth + 1, out);
    }
}

/// Compute the visible row range for a virtualized list in O(1) fixed-point math.
pub fn visible_range(
    scroll_y: Fx,
    viewport_h: Fx,
    row_h: Fx,
    total_rows: usize,
) -> std::ops::Range<usize> {
    if total_rows == 0 || row_h <= Fx::ZERO || viewport_h <= Fx::ZERO {
        return 0..0;
    }
    let start = (scroll_y.max(Fx::ZERO).raw() / row_h.raw()) as usize;
    let end_px = scroll_y.max(Fx::ZERO) + viewport_h;
    let end = ((end_px.raw() + row_h.raw() - 1) / row_h.raw()) as usize;
    start.min(total_rows)..end.min(total_rows)
}

#[allow(clippy::too_many_arguments)]
fn layout_table(
    doc: &Document,
    styles: &[ComputedStyle],
    table_id: NodeId,
    cx: Fx,
    cy: Fx,
    cw: Fx,
    ch_hint: Option<Fx>,
    measurer: &dyn TextMeasurer,
) -> (Vec<LayoutBox>, Fx) {
    // Collect row NodeIds from table or thead/tbody
    let mut rows = Vec::new();
    for &c in &doc.node(table_id).children {
        match styles[c.0].display {
            Display::None => {}
            Display::TableRow => rows.push(c),
            _ => {
                for &gc in &doc.node(c).children {
                    if styles[gc.0].display == Display::TableRow {
                        rows.push(gc);
                    }
                }
            }
        }
    }
    if rows.is_empty() {
        return (Vec::new(), Fx::ZERO);
    }

    let max_cols = rows
        .iter()
        .map(|&r| {
            doc.node(r)
                .children
                .iter()
                .filter(|&&c| styles[c.0].display == Display::TableCell)
                .count()
        })
        .max()
        .unwrap_or(0)
        .max(1);

    let col_w = cw.div_int(max_cols as i32);
    let mut row_boxes = Vec::with_capacity(rows.len());
    let mut cur_y = cy;

    for row_id in rows {
        let cells: Vec<NodeId> = doc
            .node(row_id)
            .children
            .iter()
            .copied()
            .filter(|&c| styles[c.0].display == Display::TableCell)
            .collect();
        let mut cell_boxes = Vec::with_capacity(cells.len());
        let mut row_h = Fx::ZERO;
        for (idx, cell_id) in cells.iter().enumerate() {
            let cell_x = cx + col_w.mul_int(idx as i32);
            if let Some(cb) = layout_node(
                doc,
                styles,
                *cell_id,
                cell_x,
                cur_y,
                col_w,
                ch_hint,
                Some(col_w),
                None,
                measurer,
            ) {
                row_h = row_h.max(cb.height);
                cell_boxes.push(cb);
            }
        }
        row_boxes.push(LayoutBox {
            node: Some(row_id),
            label: "tr".to_string(),
            kind: BoxKind::Block,
            x: cx,
            y: cur_y,
            width: cw,
            height: row_h,
            padding: Edges::all(Fx::ZERO),
            border: Edges::all(Fx::ZERO),
            margin: Edges::all(Fx::ZERO),
            lines: Vec::new(),
            children: cell_boxes,
        });
        cur_y += row_h;
    }

    (row_boxes, (cur_y - cy).max(Fx::ZERO))
}

#[allow(clippy::too_many_arguments)]
fn layout_grid(
    doc: &Document,
    styles: &[ComputedStyle],
    grid_id: NodeId,
    cx: Fx,
    cy: Fx,
    cw: Fx,
    avail_h: Option<Fx>,
    measurer: &dyn TextMeasurer,
) -> (Vec<LayoutBox>, Fx) {
    let style = &styles[grid_id.0];
    let gap = style.gap;
    let tracks = if style.grid_template_columns.is_empty() {
        vec![GridTrack::Fr(1)]
    } else {
        style.grid_template_columns.clone()
    };
    let ncols = tracks.len();
    let total_gap = if ncols > 1 {
        gap.mul_int((ncols - 1) as i32)
    } else {
        Fx::ZERO
    };
    let mut fixed_w = Fx::ZERO;
    let mut total_fr = 0i32;
    for t in &tracks {
        match t {
            GridTrack::Px(px) => fixed_w += *px,
            GridTrack::Fr(fr) => total_fr += *fr,
        }
    }
    let rem_w = (cw - total_gap - fixed_w).max(Fx::ZERO);
    let col_widths: Vec<Fx> = tracks
        .iter()
        .map(|t| match t {
            GridTrack::Px(px) => *px,
            GridTrack::Fr(fr) => {
                if total_fr > 0 {
                    Fx::from_raw(((rem_w.raw() as i64 * *fr as i64) / total_fr as i64) as i32)
                } else {
                    Fx::ZERO
                }
            }
        })
        .collect();

    let children: Vec<NodeId> = doc
        .node(grid_id)
        .children
        .iter()
        .copied()
        .filter(|&cid| {
            matches!(doc.node(cid).kind, NodeKind::Element(_))
                && styles[cid.0].display != Display::None
        })
        .collect();

    let mut boxes = Vec::with_capacity(children.len());
    let mut cur_y = cy;
    for (row_idx, row_chunk) in children.chunks(ncols).enumerate() {
        if row_idx > 0 {
            cur_y += gap;
        }
        let mut cur_x = cx;
        let mut row_h = Fx::ZERO;
        for (col_idx, &cid) in row_chunk.iter().enumerate() {
            let col_w = col_widths[col_idx];
            if let Some(cb) = layout_node(
                doc,
                styles,
                cid,
                cur_x,
                cur_y,
                col_w,
                avail_h,
                Some(col_w),
                None,
                measurer,
            ) {
                row_h = row_h.max(cb.height);
                boxes.push(cb);
            }
            cur_x += col_w + gap;
        }
        cur_y += row_h;
    }
    (boxes, (cur_y - cy).max(Fx::ZERO))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banelit_core::css::{InteractionState, cascade, parse_css};
    use banelit_core::html::parse_html;

    #[test]
    fn virtual_range_o1() {
        let r = visible_range(
            Fx::from_int(100),
            Fx::from_int(200),
            Fx::from_int(20),
            10_000,
        );
        assert_eq!(r, 5..15);
    }

    #[test]
    fn table_layout_two_columns() {
        let doc = parse_html(
            "t.html",
            "<html><head><style>table { width: 400px; }</style></head><body><table><tr><td>A</td><td>B</td></tr></table></body></html>",
        )
        .unwrap();
        let sheet = parse_css("t.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let styles = cascade(&doc, &[sheet], &InteractionState::default());
        let root = layout_document(
            &doc,
            &styles,
            Fx::from_int(800),
            Fx::from_int(600),
            &FixedMeasurer,
        )
        .unwrap();
        let table = &root.children[0];
        let tr = &table.children[0];
        assert_eq!(tr.children.len(), 2);
        assert_eq!(tr.children[0].width, Fx::from_int(200));
        assert_eq!(tr.children[1].x, Fx::from_int(200));
    }

    #[test]
    fn cjk_line_breaking_wraps_without_spaces() {
        let doc = parse_html(
            "cjk.html",
            "<html><head><style>p { width: 48px; font-size: 16px; }</style></head><body><p>中文测试文本换行</p></body></html>",
        )
        .unwrap();
        let sheet = parse_css("cjk.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let styles = cascade(&doc, &[sheet], &InteractionState::default());
        let root = layout_document(
            &doc,
            &styles,
            Fx::from_int(800),
            Fx::from_int(600),
            &FixedMeasurer,
        )
        .unwrap();
        let p = &root.children[0];
        assert!(
            p.lines.len() >= 2,
            "CJK text should wrap into multiple lines, got {}",
            p.lines.len()
        );
    }

    #[test]
    fn menu_and_menuitem_layout() {
        let doc = parse_html(
            "m.html",
            "<html><head><style>menu { width: 160px; } menuitem { height: 24px; }</style></head><body><menu><menuitem>Open</menuitem><menuitem>Save</menuitem></menu></body></html>",
        )
        .unwrap();
        let sheet = parse_css("m.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let styles = cascade(&doc, &[sheet], &InteractionState::default());
        let root = layout_document(
            &doc,
            &styles,
            Fx::from_int(800),
            Fx::from_int(600),
            &FixedMeasurer,
        )
        .unwrap();
        let menu = &root.children[0];
        assert_eq!(menu.width, Fx::from_int(160));
        assert_eq!(menu.height, Fx::from_int(48));
        assert_eq!(menu.children.len(), 2);
        assert_eq!(menu.children[1].y, Fx::from_int(24));
    }

    #[test]
    fn grid_layout_two_columns_with_gap() {
        let doc = parse_html(
            "g.html",
            "<html><head><style>.g { display: grid; width: 410px; grid-template-columns: 100px 1fr; gap: 10px; } .c { height: 20px; }</style></head><body><div class=\"g\"><div class=\"c\">1</div><div class=\"c\">2</div><div class=\"c\">3</div></div></body></html>",
        )
        .unwrap();
        let sheet = parse_css("g.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let styles = cascade(&doc, &[sheet], &InteractionState::default());
        let root = layout_document(
            &doc,
            &styles,
            Fx::from_int(800),
            Fx::from_int(600),
            &FixedMeasurer,
        )
        .unwrap();
        let g = &root.children[0];
        assert_eq!(g.children.len(), 3);
        assert_eq!(g.children[0].width, Fx::from_int(100));
        assert_eq!(g.children[1].x, Fx::from_int(110));
        assert_eq!(g.children[1].width, Fx::from_int(300));
        assert_eq!(g.children[2].y, Fx::from_int(30));
    }
}
