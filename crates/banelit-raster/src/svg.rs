use banelit_core::dom::{Document, NodeId, NodeKind};
use banelit_core::fx::Color;

use crate::framebuffer::{ClipRect, Framebuffer};
use crate::glyph::rasterize_edges;

#[derive(Debug, Clone)]
pub enum SvgShape {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke: (Color, f32),
    },
    Path {
        d: String,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    },
}

#[derive(Debug, Clone)]
pub struct SvgScene {
    pub vb_x: f32,
    pub vb_y: f32,
    pub vb_w: f32,
    pub vb_h: f32,
    pub shapes: Vec<SvgShape>,
}

pub fn extract_svg_scene(
    doc: &Document,
    svg_id: NodeId,
    fallback_w: f32,
    fallback_h: f32,
) -> SvgScene {
    let mut vb = (0.0f32, 0.0f32, fallback_w.max(1.0), fallback_h.max(1.0));
    if let NodeKind::Element(el) = &doc.node(svg_id).kind
        && let Some(raw) = el.attrs.get("viewbox")
    {
        let nums: Vec<f32> = raw
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            vb = (nums[0], nums[1], nums[2], nums[3]);
        }
    }

    let mut shapes = Vec::new();
    for &cid in &doc.node(svg_id).children {
        let NodeKind::Element(el) = &doc.node(cid).kind else {
            continue;
        };
        let fill = el
            .attrs
            .get("fill")
            .map(String::as_str)
            .map(parse_svg_color)
            .unwrap_or(Some(Color::rgb(0, 0, 0)));
        let stroke_w = el
            .attrs
            .get("stroke-width")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(1.0)
            .max(0.5);
        let stroke = el
            .attrs
            .get("stroke")
            .map(String::as_str)
            .and_then(parse_svg_color)
            .map(|c| (c, stroke_w));

        match el.tag.as_str() {
            "rect" => {
                let x = attr_f32(el.attrs.get("x").map(String::as_str), 0.0);
                let y = attr_f32(el.attrs.get("y").map(String::as_str), 0.0);
                let w = attr_f32(el.attrs.get("width").map(String::as_str), 0.0);
                let h = attr_f32(el.attrs.get("height").map(String::as_str), 0.0);
                if w > 0.0 && h > 0.0 {
                    shapes.push(SvgShape::Rect {
                        x,
                        y,
                        w,
                        h,
                        fill,
                        stroke,
                    });
                }
            }
            "circle" => {
                let cx = attr_f32(el.attrs.get("cx").map(String::as_str), 0.0);
                let cy = attr_f32(el.attrs.get("cy").map(String::as_str), 0.0);
                let r = attr_f32(el.attrs.get("r").map(String::as_str), 0.0);
                if r > 0.0 {
                    shapes.push(SvgShape::Circle {
                        cx,
                        cy,
                        r,
                        fill,
                        stroke,
                    });
                }
            }
            "line" => {
                let x1 = attr_f32(el.attrs.get("x1").map(String::as_str), 0.0);
                let y1 = attr_f32(el.attrs.get("y1").map(String::as_str), 0.0);
                let x2 = attr_f32(el.attrs.get("x2").map(String::as_str), 0.0);
                let y2 = attr_f32(el.attrs.get("y2").map(String::as_str), 0.0);
                if let Some(st) = stroke {
                    shapes.push(SvgShape::Line {
                        x1,
                        y1,
                        x2,
                        y2,
                        stroke: st,
                    });
                }
            }
            "path" => {
                if let Some(d) = el.attrs.get("d") {
                    shapes.push(SvgShape::Path {
                        d: d.to_string(),
                        fill,
                        stroke,
                    });
                }
            }
            _ => {}
        }
    }

    SvgScene {
        vb_x: vb.0,
        vb_y: vb.1,
        vb_w: vb.2,
        vb_h: vb.3,
        shapes,
    }
}

pub fn render_svg_clipped(
    fb: &mut Framebuffer,
    scene: &SvgScene,
    dx: i32,
    dy: i32,
    dw: i32,
    dh: i32,
    clip: ClipRect,
) {
    if dw <= 0 || dh <= 0 {
        return;
    }
    let sx = dw as f32 / scene.vb_w.max(1.0);
    let sy = dh as f32 / scene.vb_h.max(1.0);
    let map_pt = |px: f32, py: f32| -> (i64, i64) {
        let gx = (dx as f32 + (px - scene.vb_x) * sx) * 64.0;
        let gy = (dy as f32 + (py - scene.vb_y) * sy) * 64.0;
        (gx.round() as i64, gy.round() as i64)
    };

    for shape in &scene.shapes {
        match shape {
            SvgShape::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
            } => {
                let p0 = map_pt(*x, *y);
                let p1 = map_pt(*x + *w, *y);
                let p2 = map_pt(*x + *w, *y + *h);
                let p3 = map_pt(*x, *y + *h);
                let edges = vec![
                    (p0.0, p0.1, p1.0, p1.1),
                    (p1.0, p1.1, p2.0, p2.1),
                    (p2.0, p2.1, p3.0, p3.1),
                    (p3.0, p3.1, p0.0, p0.1),
                ];
                if let Some(c) = fill {
                    blend_edges(fb, &edges, *c, clip);
                }
                if let Some((c, sw)) = stroke {
                    let half = (*sw * sx.min(sy) * 32.0).max(16.0);
                    let mut sedges = Vec::new();
                    for &(ax, ay, bx, by) in &edges {
                        push_stroke_segment((ax, ay), (bx, by), half, &mut sedges);
                    }
                    blend_edges(fb, &sedges, *c, clip);
                }
            }
            SvgShape::Circle {
                cx,
                cy,
                r,
                fill,
                stroke,
            } => {
                let segs = 32;
                let mut pts = Vec::with_capacity(segs);
                for i in 0..segs {
                    let ang = (i as f32) * std::f32::consts::TAU / (segs as f32);
                    pts.push(map_pt(*cx + *r * ang.cos(), *cy + *r * ang.sin()));
                }
                let mut edges = Vec::with_capacity(segs);
                for i in 0..segs {
                    let a = pts[i];
                    let b = pts[(i + 1) % segs];
                    edges.push((a.0, a.1, b.0, b.1));
                }
                if let Some(c) = fill {
                    blend_edges(fb, &edges, *c, clip);
                }
                if let Some((c, sw)) = stroke {
                    let half = (*sw * sx.min(sy) * 32.0).max(16.0);
                    let mut sedges = Vec::new();
                    for &(ax, ay, bx, by) in &edges {
                        push_stroke_segment((ax, ay), (bx, by), half, &mut sedges);
                    }
                    blend_edges(fb, &sedges, *c, clip);
                }
            }
            SvgShape::Line {
                x1,
                y1,
                x2,
                y2,
                stroke: (c, sw),
            } => {
                let a = map_pt(*x1, *y1);
                let b = map_pt(*x2, *y2);
                let half = (*sw * sx.min(sy) * 32.0).max(16.0);
                let mut sedges = Vec::new();
                push_stroke_segment(a, b, half, &mut sedges);
                blend_edges(fb, &sedges, *c, clip);
            }
            SvgShape::Path { d, fill, stroke } => {
                let raw_edges = parse_path_edges(d, &map_pt);
                if let Some(c) = fill {
                    blend_edges(fb, &raw_edges, *c, clip);
                }
                if let Some((c, sw)) = stroke {
                    let half = (*sw * sx.min(sy) * 32.0).max(16.0);
                    let mut sedges = Vec::new();
                    for &(ax, ay, bx, by) in &raw_edges {
                        push_stroke_segment((ax, ay), (bx, by), half, &mut sedges);
                    }
                    blend_edges(fb, &sedges, *c, clip);
                }
            }
        }
    }
}

fn blend_edges(fb: &mut Framebuffer, edges: &[(i64, i64, i64, i64)], color: Color, clip: ClipRect) {
    let (px0, py0, w, h, alpha) = rasterize_edges(edges);
    if w <= 0 || h <= 0 {
        return;
    }
    for row in 0..h {
        let py = py0 + row;
        if py < clip.y || py >= clip.y + clip.h {
            continue;
        }
        for col in 0..w {
            let px = px0 + col;
            if px < clip.x || px >= clip.x + clip.w {
                continue;
            }
            let cov = alpha[(row * w + col) as usize];
            if cov > 0 {
                fb.blend_pixel(px, py, color, cov);
            }
        }
    }
}

fn push_stroke_segment(
    a: (i64, i64),
    b: (i64, i64),
    half_26_6: f32,
    out: &mut Vec<(i64, i64, i64, i64)>,
) {
    let dx = (b.0 - a.0) as f32;
    let dy = (b.1 - a.1) as f32;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.001 {
        return;
    }
    let nx = (-dy / len * half_26_6).round() as i64;
    let ny = (dx / len * half_26_6).round() as i64;
    let p0 = (a.0 + nx, a.1 + ny);
    let p1 = (b.0 + nx, b.1 + ny);
    let p2 = (b.0 - nx, b.1 - ny);
    let p3 = (a.0 - nx, a.1 - ny);
    out.push((p0.0, p0.1, p1.0, p1.1));
    out.push((p1.0, p1.1, p2.0, p2.1));
    out.push((p2.0, p2.1, p3.0, p3.1));
    out.push((p3.0, p3.1, p0.0, p0.1));
}

fn parse_path_edges<F>(d: &str, map_pt: &F) -> Vec<(i64, i64, i64, i64)>
where
    F: Fn(f32, f32) -> (i64, i64),
{
    let tokens = tokenize_path(d);
    let mut i = 0;
    let mut cmd = b'M';
    let mut cur = (0.0f32, 0.0f32);
    let mut start = (0.0f32, 0.0f32);
    let mut edges = Vec::new();

    while i < tokens.len() {
        match &tokens[i] {
            PathTok::Cmd(c) => {
                cmd = *c;
                i += 1;
                if cmd == b'Z' || cmd == b'z' {
                    let a = map_pt(cur.0, cur.1);
                    let b = map_pt(start.0, start.1);
                    if a != b {
                        edges.push((a.0, a.1, b.0, b.1));
                    }
                    cur = start;
                }
            }
            PathTok::Num(_) => match cmd {
                b'M' | b'm' => {
                    let Some((x, y, next_i)) = take_two(&tokens, i) else {
                        break;
                    };
                    i = next_i;
                    cur = if cmd == b'm' {
                        (cur.0 + x, cur.1 + y)
                    } else {
                        (x, y)
                    };
                    start = cur;
                    cmd = if cmd == b'm' { b'l' } else { b'L' };
                }
                b'L' | b'l' => {
                    let Some((x, y, next_i)) = take_two(&tokens, i) else {
                        break;
                    };
                    i = next_i;
                    let nx = if cmd == b'l' {
                        (cur.0 + x, cur.1 + y)
                    } else {
                        (x, y)
                    };
                    let a = map_pt(cur.0, cur.1);
                    let b = map_pt(nx.0, nx.1);
                    if a != b {
                        edges.push((a.0, a.1, b.0, b.1));
                    }
                    cur = nx;
                }
                b'H' | b'h' => {
                    let PathTok::Num(x) = tokens[i] else { break };
                    i += 1;
                    let nx = if cmd == b'h' { cur.0 + x } else { x };
                    let a = map_pt(cur.0, cur.1);
                    let b = map_pt(nx, cur.1);
                    if a != b {
                        edges.push((a.0, a.1, b.0, b.1));
                    }
                    cur.0 = nx;
                }
                b'V' | b'v' => {
                    let PathTok::Num(y) = tokens[i] else { break };
                    i += 1;
                    let ny = if cmd == b'v' { cur.1 + y } else { y };
                    let a = map_pt(cur.0, cur.1);
                    let b = map_pt(cur.0, ny);
                    if a != b {
                        edges.push((a.0, a.1, b.0, b.1));
                    }
                    cur.1 = ny;
                }
                b'Q' | b'q' => {
                    let Some((x1, y1, i1)) = take_two(&tokens, i) else {
                        break;
                    };
                    let Some((x2, y2, i2)) = take_two(&tokens, i1) else {
                        break;
                    };
                    i = i2;
                    let (cx, cy, ex, ey) = if cmd == b'q' {
                        (cur.0 + x1, cur.1 + y1, cur.0 + x2, cur.1 + y2)
                    } else {
                        (x1, y1, x2, y2)
                    };
                    let mut prev = map_pt(cur.0, cur.1);
                    for s in 1..=8 {
                        let t = s as f32 / 8.0;
                        let u = 1.0 - t;
                        let px = u * u * cur.0 + 2.0 * u * t * cx + t * t * ex;
                        let py = u * u * cur.1 + 2.0 * u * t * cy + t * t * ey;
                        let pt = map_pt(px, py);
                        if pt != prev {
                            edges.push((prev.0, prev.1, pt.0, pt.1));
                            prev = pt;
                        }
                    }
                    cur = (ex, ey);
                }
                b'C' | b'c' => {
                    let Some((x1, y1, i1)) = take_two(&tokens, i) else {
                        break;
                    };
                    let Some((x2, y2, i2)) = take_two(&tokens, i1) else {
                        break;
                    };
                    let Some((x3, y3, i3)) = take_two(&tokens, i2) else {
                        break;
                    };
                    i = i3;
                    let (c1x, c1y, c2x, c2y, ex, ey) = if cmd == b'c' {
                        (
                            cur.0 + x1,
                            cur.1 + y1,
                            cur.0 + x2,
                            cur.1 + y2,
                            cur.0 + x3,
                            cur.1 + y3,
                        )
                    } else {
                        (x1, y1, x2, y2, x3, y3)
                    };
                    let mut prev = map_pt(cur.0, cur.1);
                    for s in 1..=12 {
                        let t = s as f32 / 12.0;
                        let u = 1.0 - t;
                        let px = u * u * u * cur.0
                            + 3.0 * u * u * t * c1x
                            + 3.0 * u * t * t * c2x
                            + t * t * t * ex;
                        let py = u * u * u * cur.1
                            + 3.0 * u * u * t * c1y
                            + 3.0 * u * t * t * c2y
                            + t * t * t * ey;
                        let pt = map_pt(px, py);
                        if pt != prev {
                            edges.push((prev.0, prev.1, pt.0, pt.1));
                            prev = pt;
                        }
                    }
                    cur = (ex, ey);
                }
                _ => i += 1,
            },
        }
    }
    edges
}

enum PathTok {
    Cmd(u8),
    Num(f32),
}

fn take_two(tokens: &[PathTok], idx: usize) -> Option<(f32, f32, usize)> {
    if idx + 1 >= tokens.len() {
        return None;
    }
    if let (PathTok::Num(a), PathTok::Num(b)) = (&tokens[idx], &tokens[idx + 1]) {
        Some((*a, *b, idx + 2))
    } else {
        None
    }
}

fn tokenize_path(d: &str) -> Vec<PathTok> {
    let mut out = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
        } else if b.is_ascii_alphabetic() {
            out.push(PathTok::Cmd(b));
            i += 1;
        } else if b == b'-' || b == b'+' || b == b'.' || b.is_ascii_digit() {
            let start = i;
            if b == b'-' || b == b'+' {
                i += 1;
            }
            let mut seen_dot = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == b'.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            if let Ok(v) = d[start..i].parse::<f32>() {
                out.push(PathTok::Num(v));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn attr_f32(v: Option<&str>, default: f32) -> f32 {
    v.and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(default)
}

fn parse_svg_color(raw: &str) -> Option<Color> {
    let s = raw.trim().to_ascii_lowercase();
    match s.as_str() {
        "none" | "transparent" => None,
        "black" => Some(Color::rgb(0, 0, 0)),
        "white" => Some(Color::rgb(255, 255, 255)),
        "red" => Some(Color::rgb(255, 0, 0)),
        "green" => Some(Color::rgb(0, 128, 0)),
        "blue" => Some(Color::rgb(0, 0, 255)),
        "gray" | "grey" => Some(Color::rgb(128, 128, 128)),
        _ => {
            let hex = s.strip_prefix('#')?;
            match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                    Some(Color::rgb(r, g, b))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Color::rgb(r, g, b))
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Color::rgba(r, g, b, a))
                }
                _ => None,
            }
        }
    }
}
