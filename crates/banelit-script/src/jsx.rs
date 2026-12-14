//! Zero-Node JSX to `h(...)` / `React.createElement(...)` transpiler.

/// Transpiles JSX syntax in `source` into `h(...)` or `React.createElement(...)` calls.
pub fn transpile_jsx(source: &str) -> Result<String, String> {
    let use_react = uses_react_pragma(source);
    let (pragma, frag) = if use_react {
        ("React.createElement", "React.Fragment")
    } else {
        ("h", "Fragment")
    };
    let mut p = Parser::new(source, pragma, frag);
    p.parse_js_until(None)
}

fn uses_react_pragma(source: &str) -> bool {
    let has_react_import = source.contains("import React") || source.contains("import * as React");
    let has_h_import = source.contains(" h,") || source.contains(" h ") || source.contains("{h");
    has_react_import && !has_h_import
}

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    pragma: &'a str,
    frag: &'a str,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, pragma: &'a str, frag: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            pragma,
            frag,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn starts_with(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    fn parse_js_until(&mut self, stop_brace: Option<usize>) -> Result<String, String> {
        let mut out = String::with_capacity(self.src.len());
        let mut brace_depth = stop_brace.unwrap_or(0);
        let mut expect_expr = true;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];

            if stop_brace.is_some() && b == b'}' && brace_depth == 0 {
                break;
            }

            // Line comment
            if b == b'/' && self.peek_at(1) == Some(b'/') {
                let start = self.pos;
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                    self.pos += 1;
                }
                out.push_str(&self.src[start..self.pos]);
                continue;
            }

            // Block comment
            if b == b'/' && self.peek_at(1) == Some(b'*') {
                let start = self.pos;
                self.pos += 2;
                while self.pos + 1 < self.bytes.len()
                    && !(self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/')
                {
                    self.pos += 1;
                }
                self.pos = (self.pos + 2).min(self.bytes.len());
                out.push_str(&self.src[start..self.pos]);
                continue;
            }

            // String literal
            if b == b'\'' || b == b'"' {
                out.push_str(&self.consume_string(b)?);
                expect_expr = false;
                continue;
            }

            // Template literal
            if b == b'`' {
                out.push_str(&self.consume_template()?);
                expect_expr = false;
                continue;
            }

            // Regex literal when in expression position
            if b == b'/' && expect_expr {
                out.push_str(&self.consume_regex()?);
                expect_expr = false;
                continue;
            }

            // JSX start
            if b == b'<' && expect_expr && self.looks_like_jsx_start() {
                out.push_str(&self.parse_jsx_element()?);
                expect_expr = false;
                continue;
            }

            if b == b'{' {
                if stop_brace.is_some() {
                    brace_depth += 1;
                }
                expect_expr = true;
                out.push('{');
                self.pos += 1;
                continue;
            }

            if b == b'}' {
                if stop_brace.is_some() {
                    brace_depth = brace_depth.saturating_sub(1);
                }
                expect_expr = false;
                out.push('}');
                self.pos += 1;
                continue;
            }

            // Identifier / keyword tracking for `expect_expr`
            if is_ident_start(b) {
                let start = self.pos;
                self.pos += 1;
                while self.pos < self.bytes.len() && is_ident_cont(self.bytes[self.pos]) {
                    self.pos += 1;
                }
                let word = &self.src[start..self.pos];
                out.push_str(word);
                expect_expr = matches!(
                    word,
                    "return"
                        | "throw"
                        | "case"
                        | "default"
                        | "else"
                        | "do"
                        | "yield"
                        | "await"
                        | "typeof"
                        | "void"
                        | "delete"
                        | "in"
                        | "of"
                        | "instanceof"
                        | "new"
                );
                continue;
            }

            if b.is_ascii_digit() {
                let start = self.pos;
                self.pos += 1;
                while self.pos < self.bytes.len()
                    && (is_ident_cont(self.bytes[self.pos]) || self.bytes[self.pos] == b'.')
                {
                    self.pos += 1;
                }
                out.push_str(&self.src[start..self.pos]);
                expect_expr = false;
                continue;
            }

            if b == b'=' && self.peek_at(1) == Some(b'>') {
                out.push_str("=>");
                self.pos += 2;
                expect_expr = true;
                continue;
            }

            if !b.is_ascii_whitespace() {
                expect_expr = matches!(
                    b,
                    b'=' | b'('
                        | b'['
                        | b','
                        | b':'
                        | b';'
                        | b'?'
                        | b'!'
                        | b'&'
                        | b'|'
                        | b'+'
                        | b'-'
                        | b'*'
                        | b'%'
                        | b'^'
                        | b'~'
                        | b'<'
                        | b'>'
                );
            }

            let ch = self.src[self.pos..].chars().next().unwrap();
            out.push(ch);
            self.pos += ch.len_utf8();
        }

        Ok(out)
    }

    fn looks_like_jsx_start(&self) -> bool {
        match self.peek_at(1) {
            Some(b'>') => true,
            Some(c) if is_ident_start(c) => true,
            _ => false,
        }
    }

    fn consume_string(&mut self, quote: u8) -> Result<String, String> {
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                self.pos = (self.pos + 2).min(self.bytes.len());
                continue;
            }
            if b == quote {
                self.pos += 1;
                return Ok(self.src[start..self.pos].to_string());
            }
            self.pos += 1;
        }
        Err("unterminated string literal".into())
    }

    fn consume_template(&mut self) -> Result<String, String> {
        let mut out = String::from("`");
        self.pos += 1;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                let end = (self.pos + 2).min(self.bytes.len());
                out.push_str(&self.src[self.pos..end]);
                self.pos = end;
                continue;
            }
            if b == b'`' {
                out.push('`');
                self.pos += 1;
                return Ok(out);
            }
            if b == b'$' && self.peek_at(1) == Some(b'{') {
                out.push_str("${");
                self.pos += 2;
                out.push_str(&self.parse_js_until(Some(0))?);
                if self.peek() != Some(b'}') {
                    return Err("unterminated template expression".into());
                }
                out.push('}');
                self.pos += 1;
                continue;
            }
            let ch = self.src[self.pos..].chars().next().unwrap();
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err("unterminated template literal".into())
    }

    fn consume_regex(&mut self) -> Result<String, String> {
        let start = self.pos;
        self.pos += 1;
        let mut in_class = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                self.pos = (self.pos + 2).min(self.bytes.len());
                continue;
            }
            if b == b'[' {
                in_class = true;
            } else if b == b']' {
                in_class = false;
            } else if b == b'/' && !in_class {
                self.pos += 1;
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
                    self.pos += 1;
                }
                return Ok(self.src[start..self.pos].to_string());
            } else if b == b'\n' {
                return Err("unterminated regex literal".into());
            }
            self.pos += 1;
        }
        Err("unterminated regex literal".into())
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            if self.starts_with("//") {
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            if self.starts_with("/*") {
                self.pos += 2;
                while self.pos + 1 < self.bytes.len()
                    && !(self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/')
                {
                    self.pos += 1;
                }
                self.pos = (self.pos + 2).min(self.bytes.len());
                continue;
            }
            break;
        }
    }

    fn parse_jsx_element(&mut self) -> Result<String, String> {
        self.pos += 1; // '<'

        // Fragment: <>...</>
        if self.peek() == Some(b'>') {
            self.pos += 1;
            let children = self.parse_jsx_children("")?;
            return Ok(self.format_call(self.frag, "null", &children));
        }

        let tag_raw = self.parse_tag_name()?;
        let tag_expr = if tag_raw.contains('.')
            || tag_raw
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
        {
            tag_raw.clone()
        } else {
            js_string_literal(&tag_raw)
        };

        let props_expr = self.parse_jsx_attrs()?;
        self.skip_ws_and_comments();

        if self.starts_with("/>") {
            self.pos += 2;
            return Ok(self.format_call(&tag_expr, &props_expr, &[]));
        }

        if self.peek() != Some(b'>') {
            return Err(format!("expected '>' or '/>' after <{tag_raw}"));
        }
        self.pos += 1;

        let children = self.parse_jsx_children(&tag_raw)?;
        Ok(self.format_call(&tag_expr, &props_expr, &children))
    }

    fn parse_tag_name(&mut self) -> Result<String, String> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if is_ident_cont(b) || b == b'.' || b == b'-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err("expected JSX tag name".into());
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn parse_jsx_attrs(&mut self) -> Result<String, String> {
        let mut pairs: Vec<String> = Vec::new();
        let mut spreads: Vec<(usize, String)> = Vec::new();

        loop {
            self.skip_ws_and_comments();
            if self.starts_with("/>") || self.peek() == Some(b'>') {
                break;
            }
            if self.pos >= self.bytes.len() {
                return Err("unterminated JSX opening tag".into());
            }

            if self.peek() == Some(b'{') {
                self.pos += 1;
                self.skip_ws_and_comments();
                if !self.starts_with("...") {
                    return Err("expected spread '...expr' in JSX attribute".into());
                }
                self.pos += 3;
                let expr = self.parse_js_until(Some(0))?;
                if self.peek() != Some(b'}') {
                    return Err("unterminated JSX spread attribute".into());
                }
                self.pos += 1;
                spreads.push((pairs.len(), expr.trim().to_string()));
                continue;
            }

            let name_start = self.pos;
            while self.pos < self.bytes.len()
                && (is_ident_cont(self.bytes[self.pos])
                    || self.bytes[self.pos] == b'-'
                    || self.bytes[self.pos] == b':')
            {
                self.pos += 1;
            }
            if self.pos == name_start {
                return Err("expected JSX attribute name".into());
            }
            let attr_name = &self.src[name_start..self.pos];
            let key = if is_valid_js_ident(attr_name) {
                attr_name.to_string()
            } else {
                js_string_literal(attr_name)
            };

            self.skip_ws_and_comments();
            let val = if self.peek() == Some(b'=') {
                self.pos += 1;
                self.skip_ws_and_comments();
                match self.peek() {
                    Some(b'"') | Some(b'\'') => {
                        let q = self.peek().unwrap();
                        self.consume_string(q)?
                    }
                    Some(b'{') => {
                        self.pos += 1;
                        let expr = self.parse_js_until(Some(0))?;
                        if self.peek() != Some(b'}') {
                            return Err("unterminated JSX attribute expression".into());
                        }
                        self.pos += 1;
                        expr.trim().to_string()
                    }
                    Some(b'<') => self.parse_jsx_element()?,
                    _ => return Err(format!("invalid JSX attribute value for {attr_name}")),
                }
            } else {
                "true".to_string()
            };

            pairs.push(format!("{key}: {val}"));
        }

        if pairs.is_empty() && spreads.is_empty() {
            return Ok("null".to_string());
        }

        if spreads.is_empty() {
            return Ok(format!("{{ {} }}", pairs.join(", ")));
        }

        // Preserve prop/spread order via Object.assign({}, ...)
        let mut parts = Vec::new();
        let mut pair_idx = 0;
        for (spread_at, spread_expr) in spreads {
            if pair_idx < spread_at {
                parts.push(format!("{{ {} }}", pairs[pair_idx..spread_at].join(", ")));
                pair_idx = spread_at;
            }
            parts.push(spread_expr);
        }
        if pair_idx < pairs.len() {
            parts.push(format!("{{ {} }}", pairs[pair_idx..].join(", ")));
        }
        Ok(format!("Object.assign({{}}, {})", parts.join(", ")))
    }

    fn parse_jsx_children(&mut self, expected_tag: &str) -> Result<Vec<String>, String> {
        let mut children = Vec::new();

        while self.pos < self.bytes.len() {
            if self.starts_with("</") {
                self.pos += 2;
                self.skip_ws_and_comments();
                if expected_tag.is_empty() {
                    if self.peek() != Some(b'>') {
                        return Err("expected '</>' to close JSX fragment".into());
                    }
                    self.pos += 1;
                } else {
                    let close_tag = self.parse_tag_name()?;
                    self.skip_ws_and_comments();
                    if self.peek() != Some(b'>') {
                        return Err(format!("expected '>' in </{close_tag}>"));
                    }
                    self.pos += 1;
                    if close_tag != expected_tag {
                        return Err(format!(
                            "mismatched JSX closing tag: expected </{expected_tag}>, got </{close_tag}>"
                        ));
                    }
                }
                return Ok(children);
            }

            if self.peek() == Some(b'<') {
                children.push(self.parse_jsx_element()?);
                continue;
            }

            if self.peek() == Some(b'{') {
                self.pos += 1;
                let expr = self.parse_js_until(Some(0))?;
                if self.peek() != Some(b'}') {
                    return Err("unterminated JSX child expression".into());
                }
                self.pos += 1;
                let trimmed = strip_js_comments(expr.trim());
                if !trimmed.is_empty() {
                    children.push(expr.trim().to_string());
                }
                continue;
            }

            let text_start = self.pos;
            while self.pos < self.bytes.len()
                && self.bytes[self.pos] != b'<'
                && self.bytes[self.pos] != b'{'
            {
                self.pos += 1;
            }
            if let Some(cleaned) = clean_jsx_text(&self.src[text_start..self.pos]) {
                children.push(js_string_literal(&cleaned));
            }
        }

        if expected_tag.is_empty() {
            Err("unclosed JSX fragment <>".into())
        } else {
            Err(format!("unclosed JSX tag <{expected_tag}>"))
        }
    }

    fn format_call(&self, tag: &str, props: &str, children: &[String]) -> String {
        if children.is_empty() {
            format!("{}({tag}, {props})", self.pragma)
        } else {
            format!("{}({tag}, {props}, {})", self.pragma, children.join(", "))
        }
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$'
}

fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn is_valid_js_ident(s: &str) -> bool {
    let mut bytes = s.bytes();
    match bytes.next() {
        Some(b) if is_ident_start(b) => bytes.all(is_ident_cont),
        _ => false,
    }
}

fn js_string_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn clean_jsx_text(raw: &str) -> Option<String> {
    if !raw.contains('\n') && !raw.contains('\r') {
        return if raw.is_empty() {
            None
        } else {
            Some(raw.to_string())
        };
    }

    let lines: Vec<&str> = raw.split('\n').collect();
    let mut kept: Vec<String> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let mut s = line.trim_end_matches('\r');
        if idx > 0 {
            s = s.trim_start();
        }
        if idx + 1 < lines.len() {
            s = s.trim_end();
        }
        if !s.is_empty() {
            kept.push(s.to_string());
        }
    }
    if kept.is_empty() {
        None
    } else {
        Some(kept.join(" "))
    }
}

fn strip_js_comments(s: &str) -> String {
    let mut out = s.to_string();
    while let Some(start) = out.find("/*") {
        if let Some(end) = out[start + 2..].find("*/") {
            out.replace_range(start..start + 4 + end, "");
        } else {
            break;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transpiles_elements_props_and_children() {
        let src = r#"
            import { h } from "preact";
            export const View = ({ name }) => (
                <div class="card" data-id={1} disabled>
                    <span>Hello {name}</span>
                </div>
            );
        "#;
        let out = transpile_jsx(src).unwrap();
        assert!(out.contains(r#"h("div", { class: "card", "data-id": 1, disabled: true }"#));
        assert!(out.contains(r#"h("span", null, "Hello ", name)"#));
    }

    #[test]
    fn transpiles_fragments_spread_and_react_pragma() {
        let src = r#"
            import React from "react";
            const el = (props) => (
                <>
                    <Item id="a" {...props} />
                </>
            );
        "#;
        let out = transpile_jsx(src).unwrap();
        assert!(out.contains("React.createElement(React.Fragment, null,"));
        assert!(
            out.contains(r#"React.createElement(Item, Object.assign({}, { id: "a" }, props))"#)
        );
    }

    #[test]
    fn preserves_strings_comments_and_comparisons() {
        let src = r#"
            const s = "<div>not jsx</div>";
            const ok = a < b && c > d;
            const el = <b>{items.map((x) => <i key={x}>{x}</i>)}</b>;
        "#;
        let out = transpile_jsx(src).unwrap();
        assert!(out.contains(r#""<div>not jsx</div>""#));
        assert!(out.contains("a < b && c > d"));
        assert!(out.contains(r#"h("b", null, items.map((x) => h("i", { key: x }, x)))"#));
    }
}
