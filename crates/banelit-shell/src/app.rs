use std::collections::BTreeMap;
use std::path::PathBuf;

use banelit_core::css::{
    ComputedStyle, InteractionState, Overflow, Stylesheet, parse_css, restyle_dirty,
};
use banelit_core::dom::{DirtyFlags, NodeId, NodeKind};
use banelit_core::fx::{Color, Fx};
use banelit_core::host::Host;
use banelit_core::html::parse_html;
use banelit_diag::Result;
use banelit_layout::{LayoutBox, layout_document};
use banelit_raster::{
    DisplayItem, EmbeddedFont, Framebuffer, build_display_list_for_shell, rasterize,
};
use banelit_script::{JsEngine, QuickJsEngine, ScriptState};

use crate::editor::{TextEditor, system_clipboard_get, system_clipboard_set};
use crate::events::{SpecialKey, UiEvent};

pub struct BaneLitApp {
    pub state: ScriptState,
    pub js: Box<dyn JsEngine>,
    pub sheets: Vec<Stylesheet>,
    pub styles: Vec<ComputedStyle>,
    pub interaction: InteractionState,
    pub layout: Option<LayoutBox>,
    pub font: EmbeddedFont,
    pub fb: Framebuffer,
    pub scroll_y: i32,
    pub last_cursor: (i32, i32),
    pub editors: BTreeMap<NodeId, TextEditor>,
    pub clipboard: String,
    pub ime_preedit: String,
    pub ime_cursor_rect: Option<(i32, i32, i32, i32)>,
    pub scale_factor: Fx,
    pub open_select: Option<(NodeId, usize)>,
    pub recorded_events: Vec<UiEvent>,
    active_scrollbar: Option<(NodeId, i32)>,
    first_paint_done: bool,
    dirty_layout: bool,
    dirty_paint: bool,
}

#[derive(Clone, Copy)]
struct ScrollbarGeom {
    node: NodeId,
    track_x: i32,
    track_y: i32,
    track_w: i32,
    track_h: i32,
    thumb_y: i32,
    thumb_h: i32,
    max_scroll: i32,
    view_h: i32,
}

impl BaneLitApp {
    pub fn add_fonts(
        &mut self,
        fonts: Vec<Vec<u8>>,
        system_fallback: bool,
    ) -> std::result::Result<(), String> {
        for bytes in fonts {
            self.font.add_font_bytes(bytes)?;
        }
        if system_fallback {
            self.font.enable_system_fallback();
        }
        self.dirty_layout = true;
        self.dirty_paint = true;
        Ok(())
    }

    pub fn from_html(
        file: &str,
        html: &str,
        storage_path: PathBuf,
        width: u32,
        height: u32,
        host: Box<dyn Host>,
    ) -> Result<Self> {
        Self::from_html_with_permissions(
            file,
            html,
            storage_path,
            width,
            height,
            host,
            banelit_core::permissions::PermissionPolicy::packaged_app(),
        )
    }

    pub fn from_html_with_permissions(
        file: &str,
        html: &str,
        storage_path: PathBuf,
        width: u32,
        height: u32,
        host: Box<dyn Host>,
        permissions: banelit_core::permissions::PermissionPolicy,
    ) -> Result<Self> {
        Self::from_html_with_modules(
            file,
            html,
            storage_path,
            width,
            height,
            host,
            permissions,
            &[],
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_html_with_modules(
        file: &str,
        html: &str,
        storage_path: PathBuf,
        width: u32,
        height: u32,
        host: Box<dyn Host>,
        permissions: banelit_core::permissions::PermissionPolicy,
        modules: &[(String, String)],
    ) -> Result<Self> {
        let bench = std::env::var_os("BANELIT_BENCH_STARTUP").is_some();
        let t_all = std::time::Instant::now();
        let t0 = std::time::Instant::now();
        let doc = parse_html(file, html)?;
        let mut sheets = Vec::new();
        for sb in &doc.styles {
            sheets.push(parse_css(file, &sb.css, sb.start_line)?);
        }
        // Load local <link rel="stylesheet" href="..."> stylesheets confined to base_dir.
        if let Some(canon_base) = std::path::Path::new(file)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .and_then(|p| std::fs::canonicalize(p).ok())
        {
            for node in &doc.nodes {
                let NodeKind::Element(el) = &node.kind else {
                    continue;
                };
                if el.tag != "link"
                    || !el
                        .attrs
                        .get("rel")
                        .is_some_and(|r| r.eq_ignore_ascii_case("stylesheet"))
                {
                    continue;
                }
                let Some(href) = el.attrs.get("href") else {
                    continue;
                };
                if href.starts_with("http://") || href.starts_with("https://") {
                    return Err(banelit_diag::Diagnostic::new(
                        file,
                        1,
                        1,
                        format!("unsupported remote stylesheet `{href}`"),
                        "use a local <link rel=\"stylesheet\" href=\"...\"> path",
                    ));
                }
                let rel = href.trim_start_matches("./");
                let Ok(canon_css) = std::fs::canonicalize(canon_base.join(rel)) else {
                    return Err(banelit_diag::Diagnostic::new(
                        file,
                        1,
                        1,
                        format!("missing stylesheet `{href}`"),
                        "check the relative href path",
                    ));
                };
                if !canon_css.starts_with(&canon_base) {
                    return Err(banelit_diag::Diagnostic::new(
                        file,
                        1,
                        1,
                        format!("stylesheet `{href}` escapes app directory"),
                        "keep stylesheets inside the app directory",
                    ));
                }
                let css_src = std::fs::read_to_string(&canon_css).map_err(|e| {
                    banelit_diag::Diagnostic::new(
                        href,
                        1,
                        1,
                        format!("failed to read stylesheet: {e}"),
                        "check file permissions",
                    )
                })?;
                sheets.push(parse_css(href, &css_src, 1)?);
            }
        }
        let parse_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let scripts = doc.scripts.clone();
        let module_scripts = doc.module_scripts.clone();
        let import_maps = doc.import_maps.clone();
        let t1 = std::time::Instant::now();
        let mut state = ScriptState::new(doc, host, storage_path);
        state.permissions = permissions;
        let mut js = QuickJsEngine::new().map_err(|e| {
            banelit_diag::Diagnostic::new(file, 1, 1, e, "check QuickJS initialization")
        })?;
        if let Some(parent) = std::path::Path::new(file)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            js.set_base_dir(parent.to_path_buf());
        }
        for (name, code) in modules {
            js.register_module(name, code);
        }
        for imap in &import_maps {
            js.add_import_map_json(imap).map_err(|e| {
                banelit_diag::Diagnostic::new(file, 1, 1, e, "fix <script type=\"importmap\"> JSON")
            })?;
        }
        for script in &scripts {
            js.eval(script, &mut state).map_err(|e| {
                banelit_diag::Diagnostic::new(file, 1, 1, e, "fix JavaScript syntax/runtime error")
            })?;
        }
        for (idx, mscript) in module_scripts.iter().enumerate() {
            js.eval_module(&format!("module_{idx}.js"), mscript, &mut state)
                .map_err(|e| {
                    banelit_diag::Diagnostic::new(
                        file,
                        1,
                        1,
                        e,
                        "fix ES module syntax/runtime error",
                    )
                })?;
        }
        let js_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let t2 = std::time::Instant::now();
        let interaction = InteractionState {
            viewport_width: banelit_core::fx::Fx::from_int(width as i32),
            ..InteractionState::default()
        };
        let styles = banelit_core::css::cascade(&state.doc, &sheets, &interaction);
        state.doc.clear_all_dirty();
        let cascade_ms = t2.elapsed().as_secs_f64() * 1000.0;

        let mut app = Self {
            state,
            js: Box::new(js),
            sheets,
            styles,
            interaction,
            layout: None,
            font: EmbeddedFont::new(),
            fb: Framebuffer::new_white(width, height),
            scroll_y: 0,
            last_cursor: (0, 0),
            editors: BTreeMap::new(),
            clipboard: String::new(),
            ime_preedit: String::new(),
            ime_cursor_rect: None,
            scale_factor: Fx::ONE,
            open_select: None,
            recorded_events: Vec::new(),
            active_scrollbar: None,
            first_paint_done: false,
            dirty_layout: true,
            dirty_paint: true,
        };
        let t3 = std::time::Instant::now();
        app.relayout_if_needed();
        let layout_ms = t3.elapsed().as_secs_f64() * 1000.0;
        if bench {
            eprintln!(
                "from_html_ms={:.2} (parse={:.2} js={:.2} cascade={:.2} layout={:.2})",
                t_all.elapsed().as_secs_f64() * 1000.0,
                parse_ms,
                js_ms,
                cascade_ms,
                layout_ms
            );
        }
        Ok(app)
    }

    pub fn pump_async(&mut self) -> bool {
        match self.js.pump_timers(&mut self.state) {
            Ok(true) => {
                self.relayout_if_needed();
                self.dirty_paint = true;
                true
            }
            _ => false,
        }
    }

    pub fn next_timer_delay_ms(&mut self) -> Option<u64> {
        if self.state.timers.is_empty() {
            return None;
        }
        let now = self.state.host.now_ms();
        self.state
            .timers
            .iter()
            .map(|t| t.fire_at_ms.saturating_sub(now))
            .min()
    }

    pub fn relayout_if_needed(&mut self) {
        let any_dirty_style = self.state.doc.nodes.iter().any(|n| n.dirty.style);
        if any_dirty_style || self.styles.len() != self.state.doc.nodes.len() {
            restyle_dirty(
                &self.state.doc,
                &self.sheets,
                &self.interaction,
                &mut self.styles,
            );
            self.dirty_layout = true;
        }
        if self.dirty_layout || self.state.doc.nodes.iter().any(|n| n.dirty.layout) {
            let log_w = Fx::from_int(self.fb.width as i32).div_fx(self.scale_factor);
            let log_h = Fx::from_int(self.fb.height as i32).div_fx(self.scale_factor);
            self.layout = layout_document(&self.state.doc, &self.styles, log_w, log_h, &self.font);
            self.state.doc.clear_all_dirty();
            self.dirty_layout = false;
            self.dirty_paint = true;
            self.clamp_scroll();
        }
    }

    fn clamp_scroll(&mut self) {
        let content_h = self
            .layout
            .as_ref()
            .map(|b| b.height.to_int_round())
            .unwrap_or(0);
        let log_h = Fx::from_int(self.fb.height as i32)
            .div_fx(self.scale_factor)
            .to_int_round();
        let max_scroll = (content_h - log_h).max(0);
        self.scroll_y = self.scroll_y.clamp(0, max_scroll);
    }

    pub fn document_title(&self) -> Option<String> {
        let tid = self
            .state
            .doc
            .find_first_tag(self.state.doc.root, "title")?;
        let t: String = self
            .state
            .doc
            .node(tid)
            .children
            .iter()
            .filter_map(|&cid| match &self.state.doc.node(cid).kind {
                NodeKind::Text(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        let trimmed = t.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }

    pub fn render_if_needed(&mut self) -> bool {
        self.relayout_if_needed();
        if !self.dirty_paint {
            return false;
        }
        if self.dirty_paint {
            // Skip redundant clear if framebuffer was just initialized white and never painted yet
            if !self.first_paint_done {
                self.first_paint_done = true;
            } else {
                self.fb.clear(Color::WHITE);
            }
        }
        if let Some(root) = self.layout.take() {
            let paint_scrolls = self.paint_scroll_map();
            let mut dl = build_display_list_for_shell(
                &self.state.doc,
                &self.styles,
                &root,
                &paint_scrolls,
                self.scale_factor,
            );
            // Apply viewport scroll offset (scaled to physical pixels)
            if self.scroll_y != 0 {
                let phys_sy = Fx::from_int(self.scroll_y)
                    .mul_fx(self.scale_factor)
                    .to_int_round();
                for item in &mut dl.items {
                    match item {
                        DisplayItem::FillRect { y, .. }
                        | DisplayItem::StrokeBorder { y, .. }
                        | DisplayItem::DrawText { y, .. }
                        | DisplayItem::DrawImage { y, .. }
                        | DisplayItem::DrawSvg { y, .. } => *y -= phys_sy,
                        DisplayItem::PushClip(c) => c.y -= phys_sy,
                        DisplayItem::PopClip => {}
                    }
                }
            }
            rasterize(&dl, &mut self.fb, &mut self.font);
            self.paint_inputs(&root, self.scroll_y, &paint_scrolls);
            self.paint_scrollbars(&root, self.scroll_y, &paint_scrolls);
            self.paint_select_popup(&root);
            self.layout = Some(root);
        }
        self.dirty_paint = false;
        true
    }

    fn paint_scroll_map(&self) -> BTreeMap<NodeId, i32> {
        let mut out = BTreeMap::new();
        for (&nid, &sy) in &self.state.scroll_offsets {
            if let Some(vh) = self.state.doc.get_attribute(nid, "data-virtual-height")
                && vh.parse::<i32>().is_ok()
            {
                let row_h = self
                    .state
                    .doc
                    .get_attribute(nid, "data-row-height")
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(32)
                    .max(1);
                out.insert(nid, sy % row_h);
            } else {
                out.insert(nid, sy);
            }
        }
        out
    }

    /// Logical scrollbar geometry: (track_x, track_y, track_w, track_h, thumb_y, thumb_h, max_scroll, view_h).
    fn scrollbar_geometry(
        &self,
        b: &LayoutBox,
        nid: NodeId,
        acc_scroll_y: i32,
    ) -> Option<ScrollbarGeom> {
        if self.styles.get(nid.0).map(|s| s.overflow) != Some(Overflow::Scroll) {
            return None;
        }
        let view_h = b.content_height().to_int_round();
        let virtual_h = self
            .state
            .doc
            .get_attribute(nid, "data-virtual-height")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        let child_bottom = b
            .children
            .iter()
            .map(|c| (c.y + c.height + c.margin.bottom - b.content_y()).to_int_round())
            .max()
            .unwrap_or(0);
        let total_h = child_bottom.max(virtual_h);
        let max_scroll = (total_h - view_h).max(0);
        if max_scroll <= 0 || view_h <= 0 {
            return None;
        }
        let track_x = (b.content_x() + b.content_width() - Fx::from_int(7)).to_int_round();
        let track_y = (b.content_y() - Fx::from_int(acc_scroll_y)).to_int_round();
        let track_w = 6;
        let track_h = view_h;
        let thumb_h = ((track_h as i64 * view_h as i64) / total_h.max(1) as i64)
            .max(16)
            .min(track_h as i64) as i32;
        let cur_scroll = self.state.scroll_offsets.get(&nid).copied().unwrap_or(0);
        let thumb_y = track_y
            + ((track_h - thumb_h) as i64 * cur_scroll as i64 / max_scroll.max(1) as i64) as i32;
        Some(ScrollbarGeom {
            node: nid,
            track_x,
            track_y,
            track_w,
            track_h,
            thumb_y,
            thumb_h,
            max_scroll,
            view_h,
        })
    }

    fn hit_scrollbar(
        &self,
        b: &LayoutBox,
        lx: i32,
        ly: i32,
        acc_scroll_y: i32,
        paint_scrolls: &BTreeMap<NodeId, i32>,
    ) -> Option<ScrollbarGeom> {
        let child_scroll = acc_scroll_y
            + b.node
                .and_then(|id| paint_scrolls.get(&id).copied())
                .unwrap_or(0);
        for c in b.children.iter().rev() {
            if let Some(hit) = self.hit_scrollbar(c, lx, ly, child_scroll, paint_scrolls) {
                return Some(hit);
            }
        }
        if let Some(nid) = b.node
            && let Some(g) = self.scrollbar_geometry(b, nid, acc_scroll_y)
            && lx >= g.track_x
            && lx < g.track_x + g.track_w
            && ly >= g.track_y
            && ly < g.track_y + g.track_h
        {
            return Some(g);
        }
        None
    }

    fn find_scrollbar_geom(
        &self,
        b: &LayoutBox,
        target: NodeId,
        acc_scroll_y: i32,
        paint_scrolls: &BTreeMap<NodeId, i32>,
    ) -> Option<ScrollbarGeom> {
        if b.node == Some(target) {
            return self.scrollbar_geometry(b, target, acc_scroll_y);
        }
        let child_scroll = acc_scroll_y
            + b.node
                .and_then(|id| paint_scrolls.get(&id).copied())
                .unwrap_or(0);
        for c in &b.children {
            if let Some(g) = self.find_scrollbar_geom(c, target, child_scroll, paint_scrolls) {
                return Some(g);
            }
        }
        None
    }

    fn paint_scrollbars(
        &mut self,
        b: &LayoutBox,
        acc_scroll_y: i32,
        paint_scrolls: &BTreeMap<NodeId, i32>,
    ) {
        if let Some(nid) = b.node
            && let Some(g) = self.scrollbar_geometry(b, nid, acc_scroll_y)
        {
            let scale = self.scale_factor;
            let track_x = Fx::from_int(g.track_x).mul_fx(scale).to_int_round();
            let track_y = Fx::from_int(g.track_y).mul_fx(scale).to_int_round();
            let track_w = Fx::from_int(g.track_w).mul_fx(scale).to_int_round().max(2);
            let track_h = Fx::from_int(g.track_h).mul_fx(scale).to_int_round().max(1);
            let phys_thumb_y = Fx::from_int(g.thumb_y).mul_fx(scale).to_int_round();
            let phys_thumb_h = Fx::from_int(g.thumb_h).mul_fx(scale).to_int_round().max(8);
            let clip = banelit_raster::ClipRect {
                x: 0,
                y: 0,
                w: self.fb.width as i32,
                h: self.fb.height as i32,
            };
            self.fb.fill_rect_clipped(
                track_x,
                track_y,
                track_w,
                track_h,
                Color::rgba(0, 0, 0, 20),
                clip,
            );
            self.fb.fill_rounded_rect_clipped(
                track_x,
                phys_thumb_y,
                track_w,
                phys_thumb_h,
                2,
                Color::rgba(100, 116, 139, 180),
                clip,
            );
        }
        let child_scroll = acc_scroll_y
            + b.node
                .and_then(|id| paint_scrolls.get(&id).copied())
                .unwrap_or(0);
        for c in &b.children {
            self.paint_scrollbars(c, child_scroll, paint_scrolls);
        }
    }

    fn paint_inputs(
        &mut self,
        b: &LayoutBox,
        acc_scroll_y: i32,
        paint_scrolls: &BTreeMap<NodeId, i32>,
    ) {
        if let Some(nid) = b.node
            && let NodeKind::Element(el) = &self.state.doc.node(nid).kind
            && (el.tag == "input" || el.tag == "textarea")
        {
            let val = self
                .editors
                .get(&nid)
                .map(|e| e.text.clone())
                .or_else(|| {
                    self.state
                        .doc
                        .get_attribute(nid, "value")
                        .map(str::to_string)
                })
                .unwrap_or_default();
            let ph = self
                .state
                .doc
                .get_attribute(nid, "placeholder")
                .unwrap_or("");
            let is_placeholder = val.is_empty() && !ph.is_empty();
            let is_password = self.state.doc.get_attribute(nid, "type") == Some("password");
            let masked = if !is_placeholder && is_password {
                "•".repeat(val.chars().count())
            } else {
                String::new()
            };
            let display_str = if is_placeholder {
                ph
            } else if is_password {
                masked.as_str()
            } else {
                val.as_str()
            };
            let st = &self.styles[nid.0];
            let scale = self.scale_factor;
            let fs = st.font_size.mul_fx(scale);
            let cx = b.content_x().mul_fx(scale).to_int_round();
            let cy = (b.content_y() - Fx::from_int(acc_scroll_y))
                .mul_fx(scale)
                .to_int_round();
            let cw = b.content_width().mul_fx(scale).to_int_round().max(1);
            let ch_box = b.content_height().mul_fx(scale).to_int_round().max(1);
            let clip = banelit_raster::ClipRect {
                x: cx.max(0),
                y: cy.max(0),
                w: cw,
                h: ch_box,
            };
            let lh = fs.mul_int(5).div_int(4).to_int_round().max(1);
            let asc = self.font.ascender_px(fs);
            let color = if is_placeholder {
                Color::rgb(140, 140, 140)
            } else {
                st.color
            };

            let focused = self.interaction.focused == Some(nid);
            let caret_chars = if focused {
                self.editors.get(&nid).map(|e| e.caret).unwrap_or(0)
            } else {
                0
            };
            let sel_range = if focused {
                self.editors.get(&nid).and_then(|e| e.selection_range())
            } else {
                None
            };

            // Lay out characters into (char_idx, x, y, ch) for multiline wrapping
            let is_multiline = el.tag == "textarea";
            let mut pen_x = Fx::from_int(cx);
            let mut line_y = cy;
            let mut caret_pos = (cx, cy);
            let max_x = Fx::from_int(cx + cw);

            for (idx, ch) in display_str.chars().enumerate() {
                if !is_placeholder && focused && idx == caret_chars {
                    caret_pos = (pen_x.to_int_round(), line_y);
                }
                if ch == '\n' && is_multiline {
                    pen_x = Fx::from_int(cx);
                    line_y += lh;
                    continue;
                }
                let g_adv = self.font.glyph_advance(ch, fs);
                if is_multiline && pen_x + g_adv > max_x && pen_x > Fx::from_int(cx) {
                    pen_x = Fx::from_int(cx);
                    line_y += lh;
                }
                let char_x = pen_x.to_int_round();
                let char_w = g_adv.to_int_round().max(1);

                if !is_placeholder
                    && let Some((s0, s1)) = sel_range
                    && idx >= s0
                    && idx < s1
                {
                    self.fb.fill_rect_clipped(
                        char_x,
                        line_y,
                        char_w,
                        lh,
                        Color::rgb(179, 212, 252),
                        clip,
                    );
                }

                let g = self.font.rasterize_char(ch, fs);
                let gx0 = char_x + g.bearing_x;
                let gy0 = line_y + asc - g.bearing_y;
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
                            self.fb.blend_pixel(px, py, color, cov);
                        }
                    }
                }
                pen_x += g_adv;
            }
            if focused && (is_placeholder || caret_chars >= val.chars().count()) {
                caret_pos = if is_placeholder {
                    (cx, cy)
                } else {
                    (pen_x.to_int_round(), line_y)
                };
            }

            // IME preedit with underline
            if focused && !self.ime_preedit.is_empty() {
                let mut ime_x = Fx::from_int(caret_pos.0);
                let pre_text = self.ime_preedit.clone();
                let start_x = caret_pos.0;
                for ch in pre_text.chars() {
                    let g = self.font.rasterize_char(ch, fs);
                    let gx0 = ime_x.to_int_round() + g.bearing_x;
                    let gy0 = caret_pos.1 + asc - g.bearing_y;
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
                                self.fb.blend_pixel(px, py, color, cov);
                            }
                        }
                    }
                    ime_x += g.advance_px;
                }
                let pre_w = (ime_x.to_int_round() - start_x).max(1);
                self.fb
                    .fill_rect_clipped(start_x, caret_pos.1 + lh - 2, pre_w, 2, color, clip);
                caret_pos.0 = ime_x.to_int_round();
            }

            // Caret
            if focused {
                self.ime_cursor_rect = Some((caret_pos.0, caret_pos.1, 2, lh));
                self.fb
                    .fill_rect_clipped(caret_pos.0, caret_pos.1, 2, lh, Color::BLACK, clip);
            }
        }
        let child_scroll = acc_scroll_y
            + b.node
                .and_then(|id| paint_scrolls.get(&id).copied())
                .unwrap_or(0);
        for c in &b.children {
            self.paint_inputs(c, child_scroll, paint_scrolls);
        }
    }

    pub fn handle_event(&mut self, ev: UiEvent) {
        crate::events::record_crash_trace_event(&ev);
        self.recorded_events.push(ev.clone());
        match ev {
            UiEvent::SetScaleFactor { raw_fx } => {
                if raw_fx >= 64 {
                    self.scale_factor = Fx::from_raw(raw_fx);
                    self.dirty_layout = true;
                }
            }
            UiEvent::Resize { w, h } => {
                if w > 0 && h > 0 {
                    self.fb = Framebuffer::new(w, h);
                    self.interaction.viewport_width = Fx::from_int(w as i32);
                    self.styles = banelit_core::css::cascade(
                        &self.state.doc,
                        &self.sheets,
                        &self.interaction,
                    );
                    self.dirty_layout = true;
                }
            }
            UiEvent::Scroll { dy } => {
                let (lx, ly) = self.to_logical(self.last_cursor.0, self.last_cursor.1);
                let log_dy = Fx::from_int(dy).div_fx(self.scale_factor).to_int_round();
                let paint_scrolls = self.paint_scroll_map();
                let hit = self
                    .layout
                    .as_ref()
                    .and_then(|r| hit_test(r, lx, ly + self.scroll_y, &paint_scrolls));
                let mut scrolled_node = None;
                let mut cur = hit;
                while let Some(id) = cur {
                    if self.styles.get(id.0).map(|s| s.overflow) == Some(Overflow::Scroll) {
                        scrolled_node = Some(id);
                        break;
                    }
                    cur = self.state.doc.node(id).parent;
                }
                if let Some(nid) = scrolled_node {
                    let max_scroll = self.max_scroll_for_node(nid);
                    let cur_y = self.state.scroll_offsets.get(&nid).copied().unwrap_or(0);
                    let next_y = (cur_y + log_dy).clamp(0, max_scroll);
                    if next_y != cur_y {
                        self.state.scroll_offsets.insert(nid, next_y);
                        let _ = self.js.dispatch_event(nid, "scroll", &mut self.state);
                        self.dirty_paint = true;
                    }
                } else {
                    let prev_y = self.scroll_y;
                    self.scroll_y += log_dy;
                    self.clamp_scroll();
                    if self.scroll_y != prev_y {
                        self.dirty_paint = true;
                    }
                }
            }
            UiEvent::MouseUp { .. } => {
                self.active_scrollbar = None;
            }
            UiEvent::MouseMove { x, y } => {
                self.last_cursor = (x, y);
                let (lx, ly) = self.to_logical(x, y);
                if let Some((sel_id, _)) = self.open_select {
                    let opts = self.select_options(sel_id);
                    if let Some((px, py, pw, ph)) = self.select_popup_rect(sel_id, opts.len())
                        && lx >= px
                        && lx < px + pw
                        && ly >= py
                        && ly < py + ph
                        && !opts.is_empty()
                    {
                        let idx = (((ly - py) / 26) as usize).min(opts.len() - 1);
                        self.commit_select_index(sel_id, idx);
                        self.relayout_if_needed();
                        return;
                    }
                    self.open_select = None;
                    self.dirty_paint = true;
                }
                let paint_scrolls = self.paint_scroll_map();
                if let Some((nid, grab_off)) = self.active_scrollbar {
                    if let Some(root) = &self.layout
                        && let Some(g) =
                            self.find_scrollbar_geom(root, nid, self.scroll_y, &paint_scrolls)
                    {
                        let avail = (g.track_h - g.thumb_h).max(1);
                        let pos = (ly - grab_off - g.track_y).clamp(0, avail);
                        let next_y = ((pos as i64 * g.max_scroll as i64) / avail as i64) as i32;
                        self.state.scroll_offsets.insert(nid, next_y);
                        let _ = self.js.dispatch_event(nid, "scroll", &mut self.state);
                        self.dirty_paint = true;
                    }
                    self.relayout_if_needed();
                    return;
                }
                let hit = self
                    .layout
                    .as_ref()
                    .and_then(|r| hit_test(r, lx, ly + self.scroll_y, &paint_scrolls));
                let prev = self.interaction.hovered.clone();
                self.interaction.hovered.clear();
                if let Some(id) = hit {
                    let mut cur = Some(id);
                    while let Some(n) = cur {
                        self.interaction.hovered.insert(n);
                        cur = self.state.doc.node(n).parent;
                    }
                }
                if self.interaction.hovered != prev {
                    for &id in self.interaction.hovered.symmetric_difference(&prev) {
                        self.state.doc.mark_dirty(id, DirtyFlags::ALL);
                    }
                }
            }
            UiEvent::Click { x, y } => {
                self.last_cursor = (x, y);
                let (lx, ly) = self.to_logical(x, y);
                if let Some((sel_id, _)) = self.open_select {
                    let opts = self.select_options(sel_id);
                    if let Some((px, py, pw, ph)) = self.select_popup_rect(sel_id, opts.len())
                        && lx >= px
                        && lx < px + pw
                        && ly >= py
                        && ly < py + ph
                        && !opts.is_empty()
                    {
                        let idx = (((ly - py) / 26) as usize).min(opts.len() - 1);
                        self.commit_select_index(sel_id, idx);
                        self.relayout_if_needed();
                        return;
                    }
                    self.open_select = None;
                    self.dirty_paint = true;
                }
                let paint_scrolls = self.paint_scroll_map();
                if let Some(root) = &self.layout
                    && let Some(g) = self.hit_scrollbar(root, lx, ly, self.scroll_y, &paint_scrolls)
                {
                    if ly >= g.thumb_y && ly < g.thumb_y + g.thumb_h {
                        self.active_scrollbar = Some((g.node, ly - g.thumb_y));
                    } else {
                        let cur = self.state.scroll_offsets.get(&g.node).copied().unwrap_or(0);
                        let next_y = if ly < g.thumb_y {
                            (cur - g.view_h).max(0)
                        } else {
                            (cur + g.view_h).min(g.max_scroll)
                        };
                        self.state.scroll_offsets.insert(g.node, next_y);
                        let _ = self.js.dispatch_event(g.node, "scroll", &mut self.state);
                        self.dirty_paint = true;
                    }
                    self.relayout_if_needed();
                    return;
                }
                let raw_hit = self
                    .layout
                    .as_ref()
                    .and_then(|r| hit_test(r, lx, ly + self.scroll_y, &paint_scrolls));
                let hit = raw_hit.and_then(|nid| {
                    let mut cur = Some(nid);
                    while let Some(id) = cur {
                        if let NodeKind::Element(el) = &self.state.doc.node(id).kind
                            && el.tag == "label"
                            && let Some(target_id) = el.attrs.get("for")
                        {
                            return self.state.doc.get_element_by_id(target_id).or(Some(nid));
                        }
                        cur = self.state.doc.node(id).parent;
                    }
                    Some(nid)
                });
                let old_focus = self.interaction.focused;
                self.interaction.focused = hit;
                if old_focus != hit {
                    if let Some(o) = old_focus {
                        self.state.doc.mark_dirty(o, DirtyFlags::ALL);
                    }
                    if let Some(n) = hit {
                        self.state.doc.mark_dirty(n, DirtyFlags::ALL);
                    }
                    self.dirty_paint = true;
                }
                if let Some(nid) = hit {
                    let nid_gen = self.state.doc.node(nid).generation;
                    let control_kind = match &self.state.doc.node(nid).kind {
                        NodeKind::Element(el) if !el.attrs.contains_key("disabled") => {
                            if el.tag == "input" {
                                match el.attrs.get("type").map(String::as_str) {
                                    Some("checkbox") => Some(0u8),
                                    Some("radio") => Some(1u8),
                                    Some("range") => Some(3u8),
                                    Some("file") => Some(4u8),
                                    _ => None,
                                }
                            } else if el.tag == "select" {
                                Some(2u8)
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    if control_kind == Some(0) {
                        if self.state.doc.get_attribute(nid, "checked").is_some() {
                            self.state.doc.remove_attribute(nid, "checked");
                        } else {
                            self.state.doc.set_attribute(nid, "checked", "");
                        }
                        self.dirty_paint = true;
                        let _ = self.js.dispatch_event(nid, "change", &mut self.state);
                    } else if control_kind == Some(3) {
                        if let Some(root) = &self.layout
                            && let Some(b) = find_layout_box(root, nid)
                        {
                            let min = self
                                .state
                                .doc
                                .get_attribute(nid, "min")
                                .and_then(|s| s.parse::<f32>().ok())
                                .unwrap_or(0.0);
                            let max = self
                                .state
                                .doc
                                .get_attribute(nid, "max")
                                .and_then(|s| s.parse::<f32>().ok())
                                .unwrap_or(100.0);
                            let bx = b.content_x().to_int_round();
                            let bw = b.content_width().to_int_round().max(1);
                            let t = ((lx - bx) as f32 / bw as f32).clamp(0.0, 1.0);
                            let new_val = (min + (max - min) * t).round() as i64;
                            self.state
                                .doc
                                .set_attribute(nid, "value", &new_val.to_string());
                            self.dirty_paint = true;
                            let _ = self.js.dispatch_event(nid, "input", &mut self.state);
                            let _ = self.js.dispatch_event(nid, "change", &mut self.state);
                        }
                    } else if control_kind == Some(4) {
                        use banelit_core::permissions::{Permission, PermissionDecision};
                        if self.state.permissions.check(Permission::Filesystem)
                            == PermissionDecision::Allow
                            && let Ok(Some(picked)) =
                                self.state.host.open_file_dialog("Choose file")
                        {
                            self.state.doc.set_attribute(nid, "value", &picked);
                            self.dirty_paint = true;
                            let _ = self.js.dispatch_event(nid, "change", &mut self.state);
                        }
                    } else if control_kind == Some(1) {
                        let group = self
                            .state
                            .doc
                            .get_attribute(nid, "name")
                            .map(str::to_string);
                        if let Some(gname) = group {
                            let all_ids: Vec<NodeId> = (0..self.state.doc.nodes.len())
                                .map(NodeId)
                                .filter(|&id| {
                                    matches!(
                                        &self.state.doc.node(id).kind,
                                        NodeKind::Element(el)
                                            if el.tag == "input"
                                                && el.attrs.get("type").map(String::as_str) == Some("radio")
                                                && el.attrs.get("name").map(String::as_str) == Some(gname.as_str())
                                    )
                                })
                                .collect();
                            for rid in all_ids {
                                self.state.doc.remove_attribute(rid, "checked");
                            }
                        }
                        self.state.doc.set_attribute(nid, "checked", "");
                        self.dirty_paint = true;
                        let _ = self.js.dispatch_event(nid, "change", &mut self.state);
                    } else if control_kind == Some(2) {
                        let opts = self.select_options(nid);
                        if !opts.is_empty() {
                            let cur_val = self.state.doc.get_attribute(nid, "value");
                            let cur_idx = opts
                                .iter()
                                .position(|(cid, val, _)| {
                                    self.state.doc.get_attribute(*cid, "selected").is_some()
                                        || cur_val == Some(val.as_str())
                                })
                                .unwrap_or(0);
                            self.open_select = Some((nid, cur_idx));
                            self.dirty_paint = true;
                        }
                    } else if let NodeKind::Element(el) = &self.state.doc.node(nid).kind
                        && (el.tag == "input" || el.tag == "textarea")
                    {
                        let attr_val = self
                            .state
                            .doc
                            .get_attribute(nid, "value")
                            .unwrap_or("")
                            .to_string();
                        self.editors
                            .entry(nid)
                            .and_modify(|ed| ed.set_text(&attr_val))
                            .or_insert_with(|| TextEditor::new(attr_val));
                    }
                    // Bubble click up to nearest ancestor with listener or clicked node
                    if self.state.doc.node(nid).generation != nid_gen {
                        self.relayout_if_needed();
                        return;
                    }
                    let mut cur = Some(nid);
                    while let Some(id) = cur {
                        if self
                            .state
                            .listeners
                            .contains_key(&(id.0, "click".to_string()))
                        {
                            let _ = self.js.dispatch_event(id, "click", &mut self.state);
                            break;
                        }
                        cur = self.state.doc.node(id).parent;
                    }
                    // Synthesize <form> submit when clicking a submit button inside a form
                    if self.state.doc.node(nid).generation == nid_gen {
                        let mut bcur = Some(nid);
                        let mut is_submit_btn = false;
                        while let Some(bid) = bcur {
                            match &self.state.doc.node(bid).kind {
                                NodeKind::Element(el) => {
                                    is_submit_btn = (el.tag == "button"
                                        && el.attrs.get("type").map(String::as_str)
                                            != Some("button")
                                        && el.attrs.get("type").map(String::as_str)
                                            != Some("reset"))
                                        || (el.tag == "input"
                                            && el.attrs.get("type").map(String::as_str)
                                                == Some("submit"));
                                    break;
                                }
                                NodeKind::Text(_) => bcur = self.state.doc.node(bid).parent,
                                NodeKind::Document => break,
                            }
                        }
                        if is_submit_btn {
                            let mut fcur = bcur.and_then(|bid| self.state.doc.node(bid).parent);
                            while let Some(fid) = fcur {
                                if matches!(
                                    &self.state.doc.node(fid).kind,
                                    NodeKind::Element(el) if el.tag == "form"
                                ) {
                                    let _ = self.js.dispatch_event(fid, "submit", &mut self.state);
                                    break;
                                }
                                fcur = self.state.doc.node(fid).parent;
                            }
                        }
                    }
                }
            }
            UiEvent::KeyChar { ch } => {
                if !self.font.has_glyph(ch) {
                    self.font.warn_missing_glyph(ch);
                    if EmbeddedFont::is_cjk_char(ch) || std::env::var_os("BANELIT_DEV").is_some() {
                        let pack = EmbeddedFont::suggested_pack(ch);
                        self.state.console_logs.push(format!(
                            "warning: missing glyph for '{ch}' (U+{:04X}); rebuild with --fonts {pack}",
                            ch as u32
                        ));
                    }
                }
                if let Some(fid) = self.interaction.focused {
                    let is_editable = matches!(
                        &self.state.doc.node(fid).kind,
                        NodeKind::Element(el) if el.tag == "input" || el.tag == "textarea"
                    );
                    if is_editable {
                        let attr_val = self
                            .state
                            .doc
                            .get_attribute(fid, "value")
                            .unwrap_or("")
                            .to_string();
                        let ed = self
                            .editors
                            .entry(fid)
                            .or_insert_with(|| TextEditor::new(attr_val));
                        let mut buf = [0u8; 4];
                        ed.insert_str(ch.encode_utf8(&mut buf));
                        let new_val = ed.text.clone();
                        self.state.doc.set_attribute(fid, "value", &new_val);
                        let _ = self.js.dispatch_event(fid, "input", &mut self.state);
                        self.dirty_paint = true;
                    }
                }
            }
            UiEvent::ImePreedit { text } => {
                for ch in text.chars() {
                    if !self.font.has_glyph(ch) {
                        self.font.warn_missing_glyph(ch);
                    }
                }
                self.ime_preedit = text;
                self.dirty_paint = true;
            }
            UiEvent::ImeCommit { text } => {
                for ch in text.chars() {
                    if !self.font.has_glyph(ch) {
                        self.font.warn_missing_glyph(ch);
                        if EmbeddedFont::is_cjk_char(ch)
                            || std::env::var_os("BANELIT_DEV").is_some()
                        {
                            let pack = EmbeddedFont::suggested_pack(ch);
                            self.state.console_logs.push(format!(
                                "warning: missing glyph for '{ch}' (U+{:04X}); rebuild with --fonts {pack}",
                                ch as u32
                            ));
                        }
                    }
                }
                self.ime_preedit.clear();
                if let Some(fid) = self.interaction.focused
                    && matches!(
                        &self.state.doc.node(fid).kind,
                        NodeKind::Element(el) if el.tag == "input" || el.tag == "textarea"
                    )
                {
                    let attr_val = self
                        .state
                        .doc
                        .get_attribute(fid, "value")
                        .unwrap_or("")
                        .to_string();
                    let ed = self
                        .editors
                        .entry(fid)
                        .or_insert_with(|| TextEditor::new(&attr_val));
                    ed.insert_str(&text);
                    let new_val = ed.text.clone();
                    self.state.doc.set_attribute(fid, "value", &new_val);
                    let _ = self.js.dispatch_event(fid, "input", &mut self.state);
                    self.relayout_if_needed();
                    self.dirty_paint = true;
                }
            }
            UiEvent::KeySpecial { key, shift } => {
                if let Some((sel_id, hi_idx)) = self.open_select {
                    let count = self.select_options(sel_id).len();
                    if count > 0 {
                        match key {
                            SpecialKey::Down => {
                                self.open_select = Some((sel_id, (hi_idx + 1).min(count - 1)));
                                self.dirty_paint = true;
                                return;
                            }
                            SpecialKey::Up => {
                                self.open_select = Some((sel_id, hi_idx.saturating_sub(1)));
                                self.dirty_paint = true;
                                return;
                            }
                            SpecialKey::Enter => {
                                self.commit_select_index(sel_id, hi_idx.min(count - 1));
                                self.relayout_if_needed();
                                return;
                            }
                            SpecialKey::Escape => {
                                self.open_select = None;
                                self.dirty_paint = true;
                                return;
                            }
                            _ => {}
                        }
                    }
                } else if let Some(fid) = self.interaction.focused
                    && matches!(
                        &self.state.doc.node(fid).kind,
                        NodeKind::Element(el) if el.tag == "select" && !el.attrs.contains_key("disabled")
                    )
                    && matches!(key, SpecialKey::Enter | SpecialKey::Down | SpecialKey::Up)
                {
                    let opts = self.select_options(fid);
                    if !opts.is_empty() {
                        let cur_val = self.state.doc.get_attribute(fid, "value");
                        let cur_idx = opts
                            .iter()
                            .position(|(cid, val, _)| {
                                self.state.doc.get_attribute(*cid, "selected").is_some()
                                    || cur_val == Some(val.as_str())
                            })
                            .unwrap_or(0);
                        self.open_select = Some((fid, cur_idx));
                        self.dirty_paint = true;
                        return;
                    }
                }
                if key == SpecialKey::Tab {
                    let focusables = self.collect_focusables();
                    if !focusables.is_empty() {
                        let next_id = match self
                            .interaction
                            .focused
                            .and_then(|cur| focusables.iter().position(|&id| id == cur))
                        {
                            Some(idx) if shift => {
                                focusables[(idx + focusables.len() - 1) % focusables.len()]
                            }
                            Some(idx) => focusables[(idx + 1) % focusables.len()],
                            None if shift => focusables[focusables.len() - 1],
                            None => focusables[0],
                        };
                        let old = self.interaction.focused.replace(next_id);
                        if let Some(o) = old {
                            self.state.doc.mark_dirty(o, DirtyFlags::ALL);
                        }
                        self.state.doc.mark_dirty(next_id, DirtyFlags::ALL);
                        self.dirty_paint = true;
                    }
                    return;
                }
                if let Some(fid) = self.interaction.focused {
                    let is_editable = matches!(
                        &self.state.doc.node(fid).kind,
                        NodeKind::Element(el) if el.tag == "input" || el.tag == "textarea"
                    );
                    if is_editable {
                        let attr_val = self
                            .state
                            .doc
                            .get_attribute(fid, "value")
                            .unwrap_or("")
                            .to_string();
                        let ed = self
                            .editors
                            .entry(fid)
                            .or_insert_with(|| TextEditor::new(attr_val));
                        let mut changed = false;
                        match key {
                            SpecialKey::Backspace => {
                                ed.backspace();
                                changed = true;
                            }
                            SpecialKey::Delete => {
                                ed.delete();
                                changed = true;
                            }
                            SpecialKey::Enter => {
                                if matches!(&self.state.doc.node(fid).kind, NodeKind::Element(el) if el.tag == "textarea")
                                {
                                    ed.insert_str("\n");
                                    changed = true;
                                }
                            }
                            SpecialKey::Left => ed.move_left(shift),
                            SpecialKey::Right => ed.move_right(shift),
                            SpecialKey::Home => ed.home(shift),
                            SpecialKey::End => ed.end(shift),
                            SpecialKey::SelectAll => ed.select_all(),
                            SpecialKey::Copy => {
                                if let Some(sel) = ed.selected_text() {
                                    system_clipboard_set(&sel, &mut self.clipboard);
                                }
                            }
                            SpecialKey::Cut => {
                                if let Some(sel) = ed.selected_text() {
                                    system_clipboard_set(&sel, &mut self.clipboard);
                                    ed.backspace();
                                    changed = true;
                                }
                            }
                            SpecialKey::Paste => {
                                let txt = system_clipboard_get(&self.clipboard);
                                if !txt.is_empty() {
                                    ed.insert_str(&txt);
                                    changed = true;
                                }
                            }
                            SpecialKey::Undo => changed = ed.undo(),
                            SpecialKey::Redo => changed = ed.redo(),
                            SpecialKey::Escape
                            | SpecialKey::Up
                            | SpecialKey::Down
                            | SpecialKey::Tab => {}
                        }
                        if changed {
                            let new_val = ed.text.clone();
                            self.state.doc.set_attribute(fid, "value", &new_val);
                            let _ = self.js.dispatch_event(fid, "input", &mut self.state);
                        }
                        self.dirty_paint = true;
                    }
                }
            }
            UiEvent::DropFile { path } => {
                use banelit_core::permissions::{Permission, PermissionDecision};
                if self.state.permissions.check(Permission::Filesystem) == PermissionDecision::Allow
                {
                    let escaped = path.replace('\\', "\\\\").replace('"', "\\\"");
                    let detail = format!("{{\"path\":\"{escaped}\"}}");
                    let _ = self
                        .js
                        .dispatch_window_event("filedrop", &detail, &mut self.state);
                }
            }
            UiEvent::Shortcut { combo } => {
                let _ = self.js.dispatch_shortcut(&combo, &mut self.state);
                self.dirty_paint = true;
            }
        }
        self.relayout_if_needed();
    }

    fn to_logical(&self, x: i32, y: i32) -> (i32, i32) {
        if self.scale_factor == Fx::ONE {
            (x, y)
        } else {
            (
                Fx::from_int(x).div_fx(self.scale_factor).to_int_round(),
                Fx::from_int(y).div_fx(self.scale_factor).to_int_round(),
            )
        }
    }

    fn max_scroll_for_node(&self, nid: NodeId) -> i32 {
        let Some(root) = &self.layout else {
            return 0;
        };
        let Some(b) = find_layout_box(root, nid) else {
            return 0;
        };
        let view_h = b.content_height().to_int_round();
        let virtual_h = self
            .state
            .doc
            .get_attribute(nid, "data-virtual-height")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        let child_bottom = b
            .children
            .iter()
            .map(|c| (c.y + c.height + c.margin.bottom - b.content_y()).to_int_round())
            .max()
            .unwrap_or(0);
        (child_bottom.max(virtual_h) - view_h).max(0)
    }

    pub fn find_by_role_and_label(&self, role: &str, label: &str) -> Option<NodeId> {
        let tree = banelit_core::a11y::build_a11y_tree(&self.state.doc)?;
        fn find_rec(n: &banelit_core::a11y::A11yNode, role: &str, label: &str) -> Option<NodeId> {
            if n.role == role && (label.is_empty() || n.label == label) {
                return Some(n.node);
            }
            for c in &n.children {
                if let Some(found) = find_rec(c, role, label) {
                    return Some(found);
                }
            }
            None
        }
        find_rec(&tree, role, label)
    }

    fn select_options(&self, sel_id: NodeId) -> Vec<(NodeId, String, String)> {
        self.state
            .doc
            .node(sel_id)
            .children
            .iter()
            .copied()
            .filter_map(|cid| {
                if let NodeKind::Element(el) = &self.state.doc.node(cid).kind
                    && el.tag == "option"
                {
                    let mut label = String::new();
                    for &tc in &self.state.doc.node(cid).children {
                        if let NodeKind::Text(t) = &self.state.doc.node(tc).kind {
                            label.push_str(t);
                        }
                    }
                    let val = el
                        .attrs
                        .get("value")
                        .cloned()
                        .unwrap_or_else(|| label.clone());
                    Some((cid, val, label))
                } else {
                    None
                }
            })
            .collect()
    }

    fn select_popup_rect(&self, sel_id: NodeId, count: usize) -> Option<(i32, i32, i32, i32)> {
        let root = self.layout.as_ref()?;
        let b = find_layout_box(root, sel_id)?;
        let px = b.x.to_int_round();
        let py = (b.y + b.height).to_int_round() - self.scroll_y;
        let pw = b.width.to_int_round().max(120);
        let ph = (count as i32) * 26;
        Some((px, py, pw, ph))
    }

    fn commit_select_index(&mut self, sel_id: NodeId, idx: usize) {
        let opts = self.select_options(sel_id);
        if opts.is_empty() {
            self.open_select = None;
            return;
        }
        let idx = idx.min(opts.len() - 1);
        for (i, (cid, _, _)) in opts.iter().enumerate() {
            if i == idx {
                self.state.doc.set_attribute(*cid, "selected", "");
            } else {
                self.state.doc.remove_attribute(*cid, "selected");
            }
        }
        let next_val = opts[idx].1.clone();
        self.state.doc.set_attribute(sel_id, "value", &next_val);
        self.open_select = None;
        self.dirty_paint = true;
        let _ = self.js.dispatch_event(sel_id, "change", &mut self.state);
    }

    fn paint_select_popup(&mut self, root: &LayoutBox) {
        let Some((sel_id, hi_idx)) = self.open_select else {
            return;
        };
        let opts = self.select_options(sel_id);
        if opts.is_empty() {
            return;
        }
        let Some(b) = find_layout_box(root, sel_id) else {
            return;
        };
        let sf = self.scale_factor;
        let px = b.x.mul_fx(sf).to_int_round();
        let py = (b.y + b.height - Fx::from_int(self.scroll_y))
            .mul_fx(sf)
            .to_int_round();
        let pw = b.width.max(Fx::from_int(120)).mul_fx(sf).to_int_round();
        let row_h = Fx::from_int(26).mul_fx(sf).to_int_round().max(1);
        let ph = row_h * (opts.len() as i32);
        let bw = Fx::ONE.mul_fx(sf).to_int_round().max(1);
        let fs = Fx::from_int(14).mul_fx(sf);

        let mut dl = banelit_raster::DisplayList::default();
        dl.items.push(DisplayItem::FillRect {
            x: px,
            y: py,
            w: pw,
            h: ph,
            color: Color::WHITE,
            radius: 4,
        });
        for (i, (_, _, label)) in opts.iter().enumerate() {
            let ry = py + (i as i32) * row_h;
            let is_hi = i == hi_idx;
            if is_hi {
                dl.items.push(DisplayItem::FillRect {
                    x: px + bw,
                    y: ry + bw,
                    w: (pw - bw * 2).max(1),
                    h: (row_h - bw * 2).max(1),
                    color: Color::rgba(37, 99, 235, 255),
                    radius: 2,
                });
            }
            dl.items.push(DisplayItem::DrawText {
                x: px + Fx::from_int(8).mul_fx(sf).to_int_round(),
                y: ry + Fx::from_int(5).mul_fx(sf).to_int_round(),
                text: label.clone(),
                font_size: fs,
                color: if is_hi {
                    Color::WHITE
                } else {
                    Color::rgba(15, 23, 42, 255)
                },
                rtl: false,
            });
        }
        dl.items.push(DisplayItem::StrokeBorder {
            x: px,
            y: py,
            w: pw,
            h: ph,
            widths: banelit_core::css::Edges::all(bw),
            color: Color::rgba(148, 163, 184, 255),
        });
        rasterize(&dl, &mut self.fb, &mut self.font);
    }

    pub fn click_node(&mut self, nid: NodeId) -> bool {
        self.render_if_needed();
        let Some(root) = &self.layout else {
            return false;
        };
        let Some(b) = find_layout_box(root, nid) else {
            return false;
        };
        let cx = ((b.x + b.width.div_int(2))
            .mul_fx(self.scale_factor)
            .to_int_round())
        .max(0);
        let cy = (((b.y - Fx::from_int(self.scroll_y)) + b.height.div_int(2))
            .mul_fx(self.scale_factor)
            .to_int_round())
        .max(0);
        self.handle_event(UiEvent::Click { x: cx, y: cy });
        self.handle_event(UiEvent::MouseUp { x: cx, y: cy });
        self.render_if_needed();
        true
    }

    pub fn click_by_role_and_label(&mut self, role: &str, label: &str) -> bool {
        self.render_if_needed();
        let Some(nid) = self.find_by_role_and_label(role, label) else {
            return false;
        };
        self.click_node(nid)
    }

    pub fn type_by_role_and_label(&mut self, role: &str, label: &str, text: &str) -> bool {
        if !self.click_by_role_and_label(role, label) {
            return false;
        }
        for ch in text.chars() {
            self.handle_event(UiEvent::KeyChar { ch });
        }
        self.render_if_needed();
        true
    }

    fn collect_focusables(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.walk_focusables(self.state.doc.root, &mut out);
        out
    }

    fn walk_focusables(&self, nid: NodeId, out: &mut Vec<NodeId>) {
        if self
            .styles
            .get(nid.0)
            .is_some_and(|s| s.display == banelit_core::css::Display::None)
        {
            return;
        }
        if let NodeKind::Element(el) = &self.state.doc.node(nid).kind {
            let is_ctrl = matches!(
                el.tag.as_str(),
                "input" | "textarea" | "button" | "select" | "a"
            ) || el.attrs.contains_key("tabindex");
            if is_ctrl && !el.attrs.contains_key("disabled") {
                out.push(nid);
            }
        }
        for &c in &self.state.doc.node(nid).children {
            self.walk_focusables(c, out);
        }
    }

    /// Returns a JSON snapshot of live DOM count, JS heap objects, and captured console logs for DevTools.
    pub fn inspect_json(&self) -> String {
        let js_objs = self
            .js
            .as_any()
            .downcast_ref::<banelit_script::QuickJsEngine>()
            .map(|q| q.memory_usage().obj_count)
            .unwrap_or(0);
        let logs: Vec<String> = self
            .state
            .console_logs
            .iter()
            .map(|s| {
                format!(
                    "\"{}\"",
                    s.replace('\\', "\\\\")
                        .replace('"', "\\\"")
                        .replace('\n', "\\n")
                )
            })
            .collect();
        format!(
            "{{\"live_nodes\":{},\"styles\":{},\"js_objects\":{},\"console_logs\":[{}]}}",
            self.state.doc.live_node_count(),
            self.styles.len(),
            js_objs,
            logs.join(",")
        )
    }
}

fn find_layout_box(b: &LayoutBox, target: NodeId) -> Option<&LayoutBox> {
    if b.node == Some(target) {
        return Some(b);
    }
    for c in &b.children {
        if let Some(found) = find_layout_box(c, target) {
            return Some(found);
        }
    }
    None
}

fn hit_test(
    b: &LayoutBox,
    x: i32,
    y: i32,
    scroll_offsets: &BTreeMap<NodeId, i32>,
) -> Option<NodeId> {
    let bx = b.x.to_int_round();
    let by = b.y.to_int_round();
    let bw = b.width.to_int_round();
    let bh = b.height.to_int_round();
    if x < bx || y < by || x >= bx + bw || y >= by + bh {
        return None;
    }
    let child_y = y + b
        .node
        .and_then(|id| scroll_offsets.get(&id).copied())
        .unwrap_or(0);
    for c in b.children.iter().rev() {
        if let Some(hit) = hit_test(c, x, child_y, scroll_offsets) {
            return Some(hit);
        }
    }
    b.node
}
