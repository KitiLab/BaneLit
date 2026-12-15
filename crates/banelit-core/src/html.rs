use banelit_diag::{Diagnostic, Result};

use crate::dom::{Document, NodeId, StyleBlock};

const ALLOWED_TAGS: &[&str] = &[
    "html", "head", "title", "meta", "link", "noscript", "style", "script", "body", "div",
    "section", "header", "footer", "main", "nav", "form", "p", "h1", "h2", "h3", "h4", "h5", "h6",
    "ul", "ol", "li", "span", "a", "strong", "em", "i", "small", "code", "pre", "br", "hr",
    "label", "button", "input", "textarea", "select", "option", "dialog", "table", "thead",
    "tbody", "tr", "th", "td", "menu", "menuitem", "img", "canvas", "svg", "rect", "circle",
    "line", "path",
];

const VOID_TAGS: &[&str] = &["br", "hr", "input", "img", "meta", "link"];

const ALLOWED_ATTRS: &[&str] = &[
    "id",
    "class",
    "lang",
    "charset",
    "content",
    "http-equiv",
    "rel",
    "sizes",
    "media",
    "crossorigin",
    "integrity",
    "type",
    "name",
    "value",
    "min",
    "max",
    "step",
    "accept",
    "multiple",
    "placeholder",
    "disabled",
    "checked",
    "selected",
    "for",
    "open",
    "dir",
    "role",
    "aria-label",
    "title",
    "tabindex",
    "autocomplete",
    "autofocus",
    "href",
    "src",
    "alt",
    "width",
    "height",
    "viewbox",
    "x",
    "y",
    "rx",
    "ry",
    "cx",
    "cy",
    "r",
    "x1",
    "y1",
    "x2",
    "y2",
    "d",
    "fill",
    "stroke",
    "stroke-width",
];

struct Scanner<'a> {
    file: &'a str,
    src: &'a str,
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Scanner<'a> {
    fn new(file: &'a str, src: &'a str) -> Self {
        Self {
            file,
            src,
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.rest().starts_with(pat)
    }

    fn starts_with_ignore_ascii_case(&self, pat: &str) -> bool {
        let r = self.rest().as_bytes();
        let p = pat.as_bytes();
        r.len() >= p.len() && r[..p.len()].eq_ignore_ascii_case(p)
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn err(
        &self,
        line: usize,
        col: usize,
        reason: impl Into<String>,
        fix: impl Into<String>,
    ) -> Diagnostic {
        Diagnostic::new(self.file, line, col, reason, fix)
    }
}

/// Parse strict BaneLit HTML into a DOM Document.
pub fn parse_html(file: &str, src: &str) -> Result<Document> {
    let mut sc = Scanner::new(file, src);
    let mut doc = Document::new();
    let mut stack: Vec<(String, NodeId, usize, usize)> = Vec::new();
    let mut current = doc.root;

    while !sc.eof() {
        if sc.starts_with("<!--") {
            let (sl, scol) = (sc.line, sc.col);
            sc.pos += 4;
            sc.col += 4;
            if let Some(end) = sc.rest().find("-->") {
                for _ in 0..end + 3 {
                    sc.bump();
                }
                continue;
            }
            return Err(sc.err(
                sl,
                scol,
                "unterminated HTML comment",
                "close comment with `-->`",
            ));
        }

        if sc.starts_with_ignore_ascii_case("<!doctype") {
            let (sl, scol) = (sc.line, sc.col);
            while let Some(c) = sc.bump() {
                if c == '>' {
                    break;
                }
                if sc.eof() {
                    return Err(sc.err(sl, scol, "unterminated DOCTYPE", "close with `>`"));
                }
            }
            continue;
        }

        if sc.starts_with("</") {
            let (sl, scol) = (sc.line, sc.col);
            sc.bump();
            sc.bump();
            let tag = read_name(&mut sc).to_ascii_lowercase();
            sc.skip_ws();
            if sc.bump() != Some('>') {
                return Err(sc.err(
                    sl,
                    scol,
                    format!("malformed closing tag `</{tag}>`"),
                    "end closing tag with `>`",
                ));
            }
            match stack.pop() {
                Some((open_tag, _, _, _)) if open_tag == tag => {
                    current = stack.last().map(|s| s.1).unwrap_or(doc.root);
                }
                Some((open_tag, _, ol, oc)) => {
                    return Err(sc.err(
                        sl,
                        scol,
                        format!("mismatched closing tag `</{tag}>`, expected `</{open_tag}>` (opened at {ol}:{oc})"),
                        format!("close `<{open_tag}>` before `</{tag}>`"),
                    ));
                }
                None => {
                    return Err(sc.err(
                        sl,
                        scol,
                        format!("unexpected closing tag `</{tag}>`"),
                        "remove stray closing tag",
                    ));
                }
            }
            continue;
        }

        if sc.peek() == Some('<') {
            let (sl, scol) = (sc.line, sc.col);
            sc.bump();
            let tag = read_name(&mut sc).to_ascii_lowercase();
            if tag.is_empty() {
                return Err(sc.err(
                    sl,
                    scol,
                    "expected tag name after `<`",
                    "use `&lt;` for literal `<`",
                ));
            }
            if !ALLOWED_TAGS.contains(&tag.as_str()) {
                return Err(sc.err(
                    sl,
                    scol,
                    format!("unsupported HTML element `<{tag}>`"),
                    "use a supported element from docs/subset-spec.md",
                ));
            }

            let node = doc.create_element(&tag);
            let mut self_closing = false;

            loop {
                sc.skip_ws();
                if sc.starts_with("/>") {
                    sc.bump();
                    sc.bump();
                    self_closing = true;
                    break;
                }
                if sc.peek() == Some('>') {
                    sc.bump();
                    break;
                }
                if sc.eof() {
                    return Err(sc.err(
                        sl,
                        scol,
                        format!("unclosed start tag `<{tag}>`"),
                        "close tag with `>`",
                    ));
                }
                let (al, acol) = (sc.line, sc.col);
                let attr = read_attr_name(&mut sc).to_ascii_lowercase();
                if attr.is_empty() {
                    return Err(sc.err(
                        al,
                        acol,
                        "unexpected character inside tag",
                        "check attribute syntax",
                    ));
                }
                if attr == "style" {
                    return Err(sc.err(
                        al,
                        acol,
                        "inline `style` attribute is disallowed",
                        "move styles into a `<style>` block with a class or id selector",
                    ));
                }
                if !ALLOWED_ATTRS.contains(&attr.as_str()) && !attr.starts_with("data-") {
                    return Err(sc.err(
                        al,
                        acol,
                        format!("unsupported attribute `{attr}` on `<{tag}>`"),
                        "remove unsupported attribute or use `data-*`",
                    ));
                }
                sc.skip_ws();
                let val = if sc.peek() == Some('=') {
                    sc.bump();
                    sc.skip_ws();
                    read_attr_value(&mut sc, al, acol)?
                } else {
                    String::new()
                };
                doc.set_attribute(node, &attr, &val);
            }

            doc.append_child(current, node);

            if tag == "style" && !self_closing {
                let style_line = sc.line;
                let (css_text, closed) = read_raw_until(&mut sc, "</style>");
                if !closed {
                    return Err(sc.err(sl, scol, "unclosed `<style>` element", "add `</style>`"));
                }
                doc.styles.push(StyleBlock {
                    start_line: style_line,
                    css: css_text,
                });
                continue;
            }

            if tag == "script" && !self_closing {
                let (js_text, closed) = read_raw_until(&mut sc, "</script>");
                if !closed {
                    return Err(sc.err(sl, scol, "unclosed `<script>` element", "add `</script>`"));
                }
                match doc.get_attribute(node, "type") {
                    Some("importmap") => doc.import_maps.push(js_text),
                    Some("module") => {
                        if let Some(src) = doc.get_attribute(node, "src").map(str::to_string) {
                            doc.module_scripts.push(format!("import {src:?};"));
                        } else {
                            doc.module_scripts.push(js_text);
                        }
                    }
                    _ => doc.scripts.push(js_text),
                }
                continue;
            }

            if !self_closing && !VOID_TAGS.contains(&tag.as_str()) {
                const MAX_HTML_DEPTH: usize = 128;
                if stack.len() >= MAX_HTML_DEPTH {
                    return Err(Diagnostic::new(
                        file,
                        sl,
                        scol,
                        format!("HTML nesting depth exceeds {MAX_HTML_DEPTH}"),
                        "flatten deeply nested elements",
                    ));
                }
                stack.push((tag, node, sl, scol));
                current = node;
            }
            continue;
        }

        // Text node
        let (tl, tcol) = (sc.line, sc.col);
        let start = sc.pos;
        while let Some(c) = sc.peek() {
            if c == '<' {
                break;
            }
            sc.bump();
        }
        let raw = &sc.src[start..sc.pos];
        let decoded = decode_entities(raw, file, tl, tcol)?;
        if !decoded.is_empty() {
            let tnode = doc.create_text(decoded);
            doc.append_child(current, tnode);
        }
    }

    if let Some((tag, _, sl, scol)) = stack.pop() {
        return Err(sc.err(
            sl,
            scol,
            format!("unclosed element `<{tag}>`"),
            format!("add `</{tag}>`"),
        ));
    }

    Ok(doc)
}

fn read_name(sc: &mut Scanner<'_>) -> String {
    let start = sc.pos;
    while let Some(c) = sc.peek() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            sc.bump();
        } else {
            break;
        }
    }
    sc.src[start..sc.pos].to_string()
}

fn read_attr_name(sc: &mut Scanner<'_>) -> String {
    let start = sc.pos;
    while let Some(c) = sc.peek() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            sc.bump();
        } else {
            break;
        }
    }
    sc.src[start..sc.pos].to_string()
}

fn read_attr_value(sc: &mut Scanner<'_>, line: usize, col: usize) -> Result<String> {
    let quote = match sc.peek() {
        Some(q @ ('"' | '\'')) => {
            sc.bump();
            q
        }
        _ => {
            return Err(sc.err(
                line,
                col,
                "attribute value must be quoted",
                "wrap attribute value in `\"...\"`",
            ));
        }
    };
    let start = sc.pos;
    while let Some(c) = sc.peek() {
        if c == quote {
            let raw = &sc.src[start..sc.pos];
            sc.bump();
            return decode_entities(raw, sc.file, line, col);
        }
        sc.bump();
    }
    Err(sc.err(line, col, "unterminated attribute string", "close quote"))
}

fn read_raw_until(sc: &mut Scanner<'_>, end_tag: &str) -> (String, bool) {
    let start = sc.pos;
    while !sc.eof() {
        if sc.starts_with_ignore_ascii_case(end_tag) {
            let text = sc.src[start..sc.pos].to_string();
            for _ in 0..end_tag.len() {
                sc.bump();
            }
            return (text, true);
        }
        sc.bump();
    }
    (String::new(), false)
}

fn decode_entities(raw: &str, file: &str, line: usize, col: usize) -> Result<String> {
    if !raw.contains('&') {
        return Ok(raw.to_string());
    }
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    let bytes = raw.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let rest = &raw[i..];
            if let Some(semi) = rest.find(';') {
                let ent = &rest[1..semi];
                let ch = match ent {
                    "lt" => '<',
                    "gt" => '>',
                    "amp" => '&',
                    "quot" => '"',
                    "#39" | "apos" => '\'',
                    _ => {
                        return Err(Diagnostic::new(
                            file,
                            line,
                            col,
                            format!("unsupported HTML entity `&{ent};`"),
                            "use `&lt;`, `&gt;`, `&amp;`, `&quot;`, or `&#39;`",
                        ));
                    }
                };
                out.push(ch);
                i += semi + 1;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

pub fn parse_html_fragment(
    file: &str,
    src: &str,
    doc: &mut Document,
    parent: NodeId,
) -> Result<Vec<NodeId>> {
    let frag = parse_html(file, src)?;
    if !frag.styles.is_empty() || !frag.scripts.is_empty() {
        return Err(Diagnostic::new(
            file,
            1,
            1,
            "`<style>` and `<script>` are not allowed inside `innerHTML`",
            "move styles/scripts to document `<head>` or `<body>`",
        ));
    }
    let freed = doc.clear_children(parent);
    for &child in &frag.node(frag.root).children {
        clone_subtree(&frag, child, doc, parent);
    }
    Ok(freed)
}

fn clone_subtree(src_doc: &Document, src_id: NodeId, dst_doc: &mut Document, dst_parent: NodeId) {
    match &src_doc.node(src_id).kind {
        crate::dom::NodeKind::Document => {}
        crate::dom::NodeKind::Text(t) => {
            let tid = dst_doc.create_text(t);
            dst_doc.append_child(dst_parent, tid);
        }
        crate::dom::NodeKind::Element(el) => {
            let eid = dst_doc.create_element(&el.tag);
            if let Some(id) = &el.id {
                dst_doc.set_attribute(eid, "id", id);
            }
            for cls in &el.classes {
                dst_doc.add_class(eid, cls);
            }
            for (k, v) in &el.attrs {
                dst_doc.set_attribute(eid, k, v);
            }
            dst_doc.append_child(dst_parent, eid);
            for &c in &src_doc.node(src_id).children {
                clone_subtree(src_doc, c, dst_doc, eid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_inline_style() {
        let err = parse_html("test.html", "<div style=\"color:red\">hi</div>").unwrap_err();
        assert!(err.reason.contains("inline `style`"));
    }

    #[test]
    fn rejects_unknown_tag() {
        let err = parse_html("test.html", "<marquee>hi</marquee>").unwrap_err();
        assert!(err.reason.contains("unsupported HTML element"));
    }

    #[test]
    fn parses_basic_doc() {
        let doc = parse_html(
            "ok.html",
            "<!DOCTYPE html><html><head><style>div { color: red; }</style></head><body><div id=\"a\" class=\"b c\">hi &amp; bye</div></body></html>",
        )
        .unwrap();
        assert_eq!(doc.styles.len(), 1);
        assert!(doc.get_element_by_id("a").is_some());
    }

    #[test]
    fn rejects_excessive_nesting_depth() {
        let deep = format!("{}{}", "<div>".repeat(140), "</div>".repeat(140));
        let err = parse_html("deep.html", &deep).unwrap_err();
        assert!(err.reason.contains("nesting depth"));
    }

    #[test]
    fn parses_metadata_links_and_form() {
        let doc = parse_html(
            "meta.html",
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="app.css"></head><body><noscript>no js</noscript><form><input type="text"><button type="submit">Go</button></form></body></html>"#,
        )
        .unwrap();
        assert!(!doc.nodes.is_empty());
    }
}
