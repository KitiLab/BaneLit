use std::collections::{BTreeMap, BTreeSet};

use banelit_diag::{Diagnostic, Result};

use crate::dom::{Document, ElementData, NodeId, NodeKind};
use crate::fx::{Color, Fx};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    #[default]
    Block,
    Inline,
    InlineBlock,
    Flex,
    Grid,
    None,
    Table,
    TableRow,
    TableCell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxShadow {
    pub x: Fx,
    pub y: Fx,
    pub blur: Fx,
    pub spread: Fx,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridTrack {
    Px(Fx),
    Fr(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JustifyContent {
    #[default]
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignItems {
    #[default]
    Stretch,
    FlexStart,
    Center,
    FlexEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Auto,
    Default,
    Pointer,
    Text,
    NotAllowed,
    Grab,
    Move,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaQuery {
    pub min_width: Option<Fx>,
    pub max_width: Option<Fx>,
    pub print_only: bool,
}

impl MediaQuery {
    pub fn matches(&self, viewport_width: Fx) -> bool {
        if self.print_only {
            return false;
        }
        let vw = if viewport_width.0 > 0 {
            viewport_width
        } else {
            Fx::from_int(1280)
        };
        if self.min_width.is_some_and(|min_w| vw < min_w) {
            return false;
        }
        if self.max_width.is_some_and(|max_w| vw > max_w) {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontWeight {
    #[default]
    Normal,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    LineThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SizeValue {
    #[default]
    Auto,
    Px(Fx),
    Pct(Fx),
    Vw(Fx),
    Vh(Fx),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarginValue {
    #[default]
    Zero,
    Auto,
    Px(Fx),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edges<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T: Copy> Edges<T> {
    pub const fn all(v: T) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedStyle {
    pub display: Display,
    pub box_sizing: BoxSizing,
    pub width: SizeValue,
    pub height: SizeValue,
    pub min_width: SizeValue,
    pub max_width: Option<SizeValue>,
    pub min_height: SizeValue,
    pub max_height: Option<SizeValue>,
    pub margin: Edges<MarginValue>,
    pub padding: Edges<Fx>,
    pub border_width: Edges<Fx>,
    pub border_color: Color,
    pub border_style: BorderStyle,
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub flex_grow: Fx,
    pub flex_shrink: Fx,
    pub flex_basis: SizeValue,
    pub gap: Fx,
    pub grid_template_columns: Vec<GridTrack>,
    pub position: Position,
    pub top: Option<SizeValue>,
    pub right: Option<SizeValue>,
    pub bottom: Option<SizeValue>,
    pub left: Option<SizeValue>,
    pub z_index: i32,
    pub box_shadow: Option<BoxShadow>,
    pub translate_x: Fx,
    pub translate_y: Fx,
    pub transition_ms: u32,
    pub vars: BTreeMap<String, String>,
    pub overflow: Overflow,
    pub visibility: Visibility,
    pub background_color: Color,
    pub color: Color,
    pub opacity: u8,
    pub border_radius: Fx,
    pub font_family: Option<String>,
    pub font_size: Fx,
    pub font_weight: FontWeight,
    pub line_height: Option<Fx>,
    pub text_align: TextAlign,
    pub direction: Direction,
    pub text_decoration: TextDecoration,
    pub cursor: Cursor,
}

impl Default for ComputedStyle {
    fn default() -> Self {
        Self {
            display: Display::Block,
            box_sizing: BoxSizing::ContentBox,
            width: SizeValue::Auto,
            height: SizeValue::Auto,
            min_width: SizeValue::Px(Fx::ZERO),
            max_width: None,
            min_height: SizeValue::Px(Fx::ZERO),
            max_height: None,
            margin: Edges::all(MarginValue::Zero),
            padding: Edges::all(Fx::ZERO),
            border_width: Edges::all(Fx::ZERO),
            border_color: Color::BLACK,
            border_style: BorderStyle::None,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Stretch,
            flex_grow: Fx::ZERO,
            flex_shrink: Fx::ONE,
            flex_basis: SizeValue::Auto,
            gap: Fx::ZERO,
            grid_template_columns: Vec::new(),
            position: Position::Static,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            box_shadow: None,
            translate_x: Fx::ZERO,
            translate_y: Fx::ZERO,
            transition_ms: 0,
            vars: BTreeMap::new(),
            overflow: Overflow::Visible,
            visibility: Visibility::Visible,
            background_color: Color::TRANSPARENT,
            color: Color::BLACK,
            opacity: 255,
            border_radius: Fx::ZERO,
            font_family: None,
            font_size: Fx::from_int(16),
            font_weight: FontWeight::Normal,
            line_height: None,
            text_align: TextAlign::Left,
            direction: Direction::Ltr,
            text_decoration: TextDecoration::None,
            cursor: Cursor::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity(pub u16, pub u16, pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NthExpr {
    Even,
    Odd,
    Index(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoClass {
    Hover,
    Focus,
    Active,
    Disabled,
    NthChild(NthExpr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttrSelector {
    pub name: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompoundSelector {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attrs: Vec<AttrSelector>,
    pub pseudos: Vec<PseudoClass>,
    pub universal: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplexSelector {
    /// Stored left-to-right; `parts[i].0` is combinator from `parts[i-1]` to `parts[i]`.
    pub head: CompoundSelector,
    pub tail: Vec<(Combinator, CompoundSelector)>,
}

impl ComplexSelector {
    pub fn specificity(&self) -> Specificity {
        let mut a = 0u16;
        let mut b = 0u16;
        let mut c = 0u16;
        let mut count = |comp: &CompoundSelector| {
            if comp.id.is_some() {
                a += 1;
            }
            b += (comp.classes.len() + comp.attrs.len() + comp.pseudos.len()) as u16;
            if comp.tag.is_some() {
                c += 1;
            }
        };
        count(&self.head);
        for (_, comp) in &self.tail {
            count(comp);
        }
        Specificity(a, b, c)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decl {
    Display(Display),
    BoxSizing(BoxSizing),
    Width(SizeValue),
    Height(SizeValue),
    MinWidth(SizeValue),
    MaxWidth(Option<SizeValue>),
    MinHeight(SizeValue),
    MaxHeight(Option<SizeValue>),
    MarginTop(MarginValue),
    MarginRight(MarginValue),
    MarginBottom(MarginValue),
    MarginLeft(MarginValue),
    PaddingTop(Fx),
    PaddingRight(Fx),
    PaddingBottom(Fx),
    PaddingLeft(Fx),
    BorderWidth(Edges<Fx>),
    BorderTopWidth(Fx),
    BorderRightWidth(Fx),
    BorderBottomWidth(Fx),
    BorderLeftWidth(Fx),
    BorderColor(Color),
    BorderStyle(BorderStyle),
    FlexDirection(FlexDirection),
    FlexWrap(FlexWrap),
    JustifyContent(JustifyContent),
    AlignItems(AlignItems),
    FlexGrow(Fx),
    FlexShrink(Fx),
    GridTemplateColumns(Vec<GridTrack>),
    FlexBasis(SizeValue),
    Gap(Fx),
    Position(Position),
    Top(Option<SizeValue>),
    Right(Option<SizeValue>),
    Bottom(Option<SizeValue>),
    Left(Option<SizeValue>),
    ZIndex(i32),
    BoxShadow(Option<BoxShadow>),
    Transform(Fx, Fx),
    TransitionMs(u32),
    CustomProp(String, String),
    PendingVar(String, String),
    Overflow(Overflow),
    Visibility(Visibility),
    BackgroundColor(Color),
    Color(Color),
    Opacity(u8),
    BorderRadius(Fx),
    FontFamily(String),
    FontSize(Fx),
    FontWeight(FontWeight),
    LineHeight(Option<Fx>),
    TextAlign(TextAlign),
    Direction(Direction),
    TextDecoration(TextDecoration),
    Cursor(Cursor),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub media: Option<MediaQuery>,
    pub selectors: Vec<ComplexSelector>,
    pub declarations: Vec<Decl>,
}

#[derive(Debug, Clone, Default)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Default)]
pub struct InteractionState {
    pub hovered: BTreeSet<NodeId>,
    pub focused: Option<NodeId>,
    pub active: BTreeSet<NodeId>,
    pub viewport_width: Fx,
}

/// Parse strict BaneLit CSS.
pub fn parse_css(file: &str, src: &str, start_line: usize) -> Result<Stylesheet> {
    let mut sc = CssScanner::new(file, src, start_line);
    let mut rules = Vec::new();
    parse_rule_block(&mut sc, file, None, false, &mut rules)?;
    Ok(Stylesheet { rules })
}

fn parse_rule_block(
    sc: &mut CssScanner<'_>,
    file: &str,
    media: Option<&MediaQuery>,
    stop_at_brace: bool,
    rules: &mut Vec<Rule>,
) -> Result<()> {
    loop {
        sc.skip_ws_and_comments()?;
        if sc.eof() {
            if stop_at_brace {
                return Err(sc.err(sc.line, sc.col, "unclosed `@media` block", "add `}`"));
            }
            break;
        }
        if stop_at_brace && sc.peek() == Some('}') {
            sc.bump();
            break;
        }
        let (sl, scol) = (sc.line, sc.col);
        if sc.peek() == Some('@') {
            let at_head = sc
                .read_until('{')
                .ok_or_else(|| sc.err(sl, scol, "expected `{` after `@` rule", "add `{ ... }`"))?;
            let at_trim = at_head.trim();
            if !at_trim.starts_with("@media") {
                return Err(sc.err(
                    sl,
                    scol,
                    format!("unsupported CSS at-rule `{at_trim}`"),
                    "only `@media` at-rules are supported",
                ));
            }
            let mq = parse_media_query(at_trim[6..].trim(), file, sl, scol)?;
            sc.bump(); // '{'
            parse_rule_block(sc, file, Some(&mq), true, rules)?;
            continue;
        }
        let sel_str = sc.read_until('{').ok_or_else(|| {
            sc.err(
                sl,
                scol,
                "expected `{` after selector",
                "add `{ ... }` rule body",
            )
        })?;
        let selectors = parse_selector_list(sel_str, file, sl, scol)?;
        sc.bump(); // '{'
        let mut declarations = Vec::new();
        loop {
            sc.skip_ws_and_comments()?;
            if sc.eof() {
                return Err(sc.err(sl, scol, "unclosed CSS rule block", "add `}`"));
            }
            if sc.peek() == Some('}') {
                sc.bump();
                break;
            }
            let (pl, pcol) = (sc.line, sc.col);
            let prop = sc.read_until(':').ok_or_else(|| {
                sc.err(
                    pl,
                    pcol,
                    "expected `:` after property name",
                    "use `property: value;`",
                )
            })?;
            sc.bump(); // ':'
            let (vl, vcol) = (sc.line, sc.col);
            let val = sc.read_decl_value().ok_or_else(|| {
                sc.err(
                    vl,
                    vcol,
                    "unterminated declaration",
                    "end declaration with `;` or `}`",
                )
            })?;
            if sc.peek() == Some(';') {
                sc.bump();
            }
            parse_declaration(prop.trim(), val.trim(), file, pl, pcol, &mut declarations)?;
        }
        rules.push(Rule {
            media: media.cloned(),
            selectors,
            declarations,
        });
    }
    Ok(())
}

fn parse_media_query(raw: &str, file: &str, line: usize, col: usize) -> Result<MediaQuery> {
    let mut mq = MediaQuery::default();
    let lower = raw.to_ascii_lowercase();
    if lower.split_whitespace().any(|t| t == "print") && !lower.contains("not print") {
        mq.print_only = true;
    }
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open + 1..].find(')') else {
            return Err(Diagnostic::new(
                file,
                line,
                col,
                format!("unclosed `@media` condition `{raw}`"),
                "close `(` with `)`",
            ));
        };
        let cond = rest[open + 1..open + 1 + close].trim();
        if let Some((k, v)) = cond.split_once(':') {
            let k = k.trim();
            let v = v.trim();
            if k == "min-width" {
                mq.min_width = Some(Fx::parse_px(v).ok_or_else(|| {
                    Diagnostic::new(
                        file,
                        line,
                        col,
                        format!("invalid `@media` min-width `{v}`"),
                        "use px/em/rem length",
                    )
                })?);
            } else if k == "max-width" {
                mq.max_width = Some(Fx::parse_px(v).ok_or_else(|| {
                    Diagnostic::new(
                        file,
                        line,
                        col,
                        format!("invalid `@media` max-width `{v}`"),
                        "use px/em/rem length",
                    )
                })?);
            }
        }
        rest = &rest[open + 2 + close..];
    }
    Ok(mq)
}

struct CssScanner<'a> {
    file: &'a str,
    src: &'a str,
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> CssScanner<'a> {
    fn new(file: &'a str, src: &'a str, start_line: usize) -> Self {
        Self {
            file,
            src,
            pos: 0,
            line: start_line,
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
        let c = self.peek()?;
        self.pos += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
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

    fn skip_ws_and_comments(&mut self) -> Result<()> {
        loop {
            while let Some(c) = self.peek() {
                if c.is_ascii_whitespace() {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.rest().starts_with("/*") {
                let (cl, ccol) = (self.line, self.col);
                self.bump();
                self.bump();
                let mut closed = false;
                while !self.eof() {
                    if self.rest().starts_with("*/") {
                        self.bump();
                        self.bump();
                        closed = true;
                        break;
                    }
                    self.bump();
                }
                if !closed {
                    return Err(self.err(
                        cl,
                        ccol,
                        "unterminated CSS comment",
                        "close comment with `*/`",
                    ));
                }
                continue;
            }
            break;
        }
        Ok(())
    }

    fn read_until(&mut self, stop: char) -> Option<&'a str> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == stop {
                return Some(&self.src[start..self.pos]);
            }
            self.bump();
        }
        None
    }

    fn read_decl_value(&mut self) -> Option<&'a str> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == ';' || c == '}' {
                return Some(&self.src[start..self.pos]);
            }
            self.bump();
        }
        None
    }
}

fn parse_selector_list(
    s: &str,
    file: &str,
    line: usize,
    col: usize,
) -> Result<Vec<ComplexSelector>> {
    let mut out = Vec::new();
    for part in s.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(Diagnostic::new(
                file,
                line,
                col,
                "empty selector in selector list",
                "remove extra `,`",
            ));
        }
        out.push(parse_complex_selector(part, file, line, col)?);
    }
    Ok(out)
}

fn parse_complex_selector(s: &str, file: &str, line: usize, col: usize) -> Result<ComplexSelector> {
    let mut tokens: Vec<&str> = Vec::new();
    // Normalize `>` with spaces around it
    let normalized = s.replace('>', " > ");
    for tok in normalized.split_whitespace() {
        tokens.push(tok);
    }
    if tokens.is_empty() {
        return Err(Diagnostic::new(
            file,
            line,
            col,
            "empty selector",
            "provide a tag, class, or id selector",
        ));
    }
    let head = parse_compound_selector(tokens[0], file, line, col)?;
    let mut tail = Vec::new();
    let mut i = 1;
    while i < tokens.len() {
        if tokens[i] == ">" {
            i += 1;
            if i >= tokens.len() {
                return Err(Diagnostic::new(
                    file,
                    line,
                    col,
                    "expected selector after `>`",
                    "provide child selector",
                ));
            }
            tail.push((
                Combinator::Child,
                parse_compound_selector(tokens[i], file, line, col)?,
            ));
        } else {
            tail.push((
                Combinator::Descendant,
                parse_compound_selector(tokens[i], file, line, col)?,
            ));
        }
        i += 1;
    }
    Ok(ComplexSelector { head, tail })
}

fn parse_compound_selector(
    s: &str,
    file: &str,
    line: usize,
    col: usize,
) -> Result<CompoundSelector> {
    if s == "*" {
        return Ok(CompoundSelector {
            universal: true,
            ..Default::default()
        });
    }
    let mut comp = CompoundSelector::default();
    let bytes = s.as_bytes();
    let mut i = 0;

    let read_ident = |start: usize| -> usize {
        let mut j = start;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-' || bytes[j] == b'_')
        {
            j += 1;
        }
        j
    };

    if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        let j = read_ident(i);
        comp.tag = Some(s[i..j].to_ascii_lowercase());
        i = j;
    }

    while i < bytes.len() {
        match bytes[i] {
            b'.' => {
                let j = read_ident(i + 1);
                if j == i + 1 {
                    return Err(Diagnostic::new(
                        file,
                        line,
                        col,
                        format!("invalid class selector `{s}`"),
                        "add class name after `.`",
                    ));
                }
                comp.classes.push(s[i + 1..j].to_string());
                i = j;
            }
            b'#' => {
                let j = read_ident(i + 1);
                if j == i + 1 {
                    return Err(Diagnostic::new(
                        file,
                        line,
                        col,
                        format!("invalid id selector `{s}`"),
                        "add id name after `#`",
                    ));
                }
                comp.id = Some(s[i + 1..j].to_string());
                i = j;
            }
            b':' => {
                let mut j = read_ident(i + 1);
                let name = &s[i + 1..j];
                let pseudo = if name == "nth-child" && j < bytes.len() && bytes[j] == b'(' {
                    let Some(rel_end) = s[j + 1..].find(')') else {
                        return Err(Diagnostic::new(
                            file,
                            line,
                            col,
                            format!("unclosed `:nth-child(` in `{s}`"),
                            "close with `)`",
                        ));
                    };
                    let arg = s[j + 1..j + 1 + rel_end].trim();
                    j = j + 2 + rel_end;
                    let expr =
                        match arg {
                            "even" => NthExpr::Even,
                            "odd" => NthExpr::Odd,
                            _ => {
                                let n = arg.parse::<usize>().ok().filter(|&v| v > 0).ok_or_else(
                                    || {
                                        Diagnostic::new(
                                            file,
                                            line,
                                            col,
                                            format!("unsupported `:nth-child({arg})`"),
                                            "use `even`, `odd`, or positive integer",
                                        )
                                    },
                                )?;
                                NthExpr::Index(n)
                            }
                        };
                    PseudoClass::NthChild(expr)
                } else {
                    match name {
                        "hover" => PseudoClass::Hover,
                        "focus" => PseudoClass::Focus,
                        "active" => PseudoClass::Active,
                        "disabled" => PseudoClass::Disabled,
                        other => {
                            return Err(Diagnostic::new(
                                file,
                                line,
                                col,
                                format!("unsupported pseudo-class `:{other}`"),
                                "use `:hover`, `:focus`, `:active`, `:disabled`, or `:nth-child(...)`",
                            ));
                        }
                    }
                };
                comp.pseudos.push(pseudo);
                i = j;
            }
            b'[' => {
                let Some(rel_end) = s[i + 1..].find(']') else {
                    return Err(Diagnostic::new(
                        file,
                        line,
                        col,
                        format!("unclosed attribute selector `{s}`"),
                        "close with `]`",
                    ));
                };
                let inner = s[i + 1..i + 1 + rel_end].trim();
                let (name, value) = if let Some((k, v)) = inner.split_once('=') {
                    let v = v.trim();
                    let unquoted = v
                        .strip_prefix('"')
                        .and_then(|x| x.strip_suffix('"'))
                        .or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
                        .unwrap_or(v);
                    (k.trim().to_ascii_lowercase(), Some(unquoted.to_string()))
                } else {
                    (inner.to_ascii_lowercase(), None)
                };
                if name.is_empty() {
                    return Err(Diagnostic::new(
                        file,
                        line,
                        col,
                        format!("empty attribute selector `{s}`"),
                        "provide attribute name inside `[...]`",
                    ));
                }
                comp.attrs.push(AttrSelector { name, value });
                i = i + 2 + rel_end;
            }
            _ => {
                return Err(Diagnostic::new(
                    file,
                    line,
                    col,
                    format!("unsupported selector syntax `{s}`"),
                    "use tag, `.class`, `#id`, `*`, `>`, or `:hover/:focus/:active/:disabled`",
                ));
            }
        }
    }
    Ok(comp)
}

fn parse_single_grid_track(tok: &str) -> Option<GridTrack> {
    let t = tok.trim();
    if let Some(fr) = t.strip_suffix("fr") {
        let n: i32 = fr.trim().parse().ok()?;
        if n > 0 {
            return Some(GridTrack::Fr(n));
        }
        return None;
    }
    Fx::parse_px(t).map(GridTrack::Px)
}

fn parse_grid_tracks(v: &str) -> Option<Vec<GridTrack>> {
    let trimmed = v.trim();
    if let Some(inner) = trimmed
        .strip_prefix("repeat(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (count_str, track_str) = inner.split_once(',')?;
        let count: usize = count_str.trim().parse().ok()?;
        if count == 0 || count > 64 {
            return None;
        }
        let track = parse_single_grid_track(track_str)?;
        return Some(vec![track; count]);
    }
    let mut out = Vec::new();
    for tok in trimmed.split_whitespace() {
        out.push(parse_single_grid_track(tok)?);
    }
    if out.is_empty() { None } else { Some(out) }
}

fn parse_size(v: &str) -> Option<SizeValue> {
    if v == "auto" {
        return Some(SizeValue::Auto);
    }
    if let Some(p) = v.strip_suffix('%') {
        return Fx::parse_decimal(p).map(SizeValue::Pct);
    }
    if let Some(vw) = v.strip_suffix("vw") {
        return Fx::parse_decimal(vw).map(SizeValue::Vw);
    }
    if let Some(vh) = v.strip_suffix("vh") {
        return Fx::parse_decimal(vh).map(SizeValue::Vh);
    }
    Fx::parse_px(v).map(SizeValue::Px)
}

fn parse_margin_val(v: &str) -> Option<MarginValue> {
    if v == "auto" {
        Some(MarginValue::Auto)
    } else {
        Fx::parse_px(v).map(MarginValue::Px)
    }
}

fn is_supported_css_prop(p: &str) -> bool {
    matches!(
        p,
        "display"
            | "box-sizing"
            | "width"
            | "height"
            | "min-width"
            | "max-width"
            | "min-height"
            | "max-height"
            | "margin"
            | "margin-top"
            | "margin-right"
            | "margin-bottom"
            | "margin-left"
            | "padding"
            | "padding-top"
            | "padding-right"
            | "padding-bottom"
            | "padding-left"
            | "border"
            | "border-width"
            | "border-top"
            | "border-right"
            | "border-bottom"
            | "border-left"
            | "border-top-width"
            | "border-right-width"
            | "border-bottom-width"
            | "border-left-width"
            | "border-color"
            | "border-style"
            | "flex"
            | "flex-direction"
            | "flex-wrap"
            | "justify-content"
            | "align-items"
            | "flex-grow"
            | "flex-shrink"
            | "flex-basis"
            | "gap"
            | "grid-template-columns"
            | "position"
            | "top"
            | "right"
            | "bottom"
            | "left"
            | "z-index"
            | "overflow"
            | "visibility"
            | "background"
            | "background-color"
            | "color"
            | "opacity"
            | "border-radius"
            | "box-shadow"
            | "transform"
            | "transition"
            | "cursor"
            | "font-family"
            | "font-size"
            | "font-weight"
            | "line-height"
            | "text-align"
            | "text-decoration"
            | "direction"
    )
}

fn parse_box_shadow(val: &str) -> Option<BoxShadow> {
    // Split tokens respecting parentheses (e.g. rgba(0, 0, 0, 0.2))
    let mut tokens = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (i, ch) in val.char_indices() {
        match ch {
            '(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            ')' => depth = depth.saturating_sub(1),
            c if c.is_ascii_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    tokens.push(&val[s..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(s) = start {
        tokens.push(&val[s..]);
    }
    if tokens.len() < 3 || tokens.len() > 5 {
        return None;
    }
    let color = Color::parse(tokens.last()?)?;
    let x = Fx::parse_px(tokens[0])?;
    let y = Fx::parse_px(tokens[1])?;
    let blur = if tokens.len() >= 4 {
        Fx::parse_px(tokens[2])?
    } else {
        Fx::ZERO
    };
    let spread = if tokens.len() == 5 {
        Fx::parse_px(tokens[3])?
    } else {
        Fx::ZERO
    };
    Some(BoxShadow {
        x,
        y,
        blur,
        spread,
        color,
    })
}

fn parse_transform(val: &str) -> Option<(Fx, Fx)> {
    let v = val.trim();
    if v == "none" {
        return Some((Fx::ZERO, Fx::ZERO));
    }
    if let Some(inner) = v
        .strip_prefix("translate(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut parts = inner.split(',').map(str::trim);
        let x = Fx::parse_px(parts.next()?)?;
        let y = match parts.next() {
            Some(p) => Fx::parse_px(p)?,
            None => Fx::ZERO,
        };
        return Some((x, y));
    }
    if let Some(inner) = v
        .strip_prefix("translateX(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some((Fx::parse_px(inner)?, Fx::ZERO));
    }
    if let Some(inner) = v
        .strip_prefix("translateY(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some((Fx::ZERO, Fx::parse_px(inner)?));
    }
    None
}

fn parse_transition_ms(val: &str) -> Option<u32> {
    let v = val.trim();
    if v == "none" {
        return Some(0);
    }
    for tok in v.split_whitespace() {
        if let Some(ms) = tok.strip_suffix("ms") {
            return ms.parse::<f32>().ok().map(|f| f.max(0.0).round() as u32);
        }
        if let Some(sec) = tok.strip_suffix('s') {
            return sec
                .parse::<f32>()
                .ok()
                .map(|f| (f * 1000.0).max(0.0).round() as u32);
        }
    }
    None
}

fn resolve_css_vars(raw: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(pos) = rest.find("var(") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 4..];
        let mut depth = 1usize;
        let mut end = None;
        for (i, ch) in after.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end?;
        let inner = &after[..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        if let Some(val) = vars.get(name) {
            out.push_str(val);
        } else {
            out.push_str(fallback?);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn parse_4_edges<T: Copy, F: Fn(&str) -> Option<T>>(val: &str, parse_one: F) -> Option<Edges<T>> {
    let parts: Vec<&str> = val.split_whitespace().collect();
    match parts.as_slice() {
        [a] => Some(Edges::all(parse_one(a)?)),
        [v, h] => {
            let v = parse_one(v)?;
            let h = parse_one(h)?;
            Some(Edges {
                top: v,
                right: h,
                bottom: v,
                left: h,
            })
        }
        [t, h, b] => {
            let t = parse_one(t)?;
            let h = parse_one(h)?;
            let b = parse_one(b)?;
            Some(Edges {
                top: t,
                right: h,
                bottom: b,
                left: h,
            })
        }
        [t, r, b, l] => Some(Edges {
            top: parse_one(t)?,
            right: parse_one(r)?,
            bottom: parse_one(b)?,
            left: parse_one(l)?,
        }),
        _ => None,
    }
}

fn parse_declaration(
    prop: &str,
    val: &str,
    file: &str,
    line: usize,
    col: usize,
    out: &mut Vec<Decl>,
) -> Result<()> {
    let bad_val = || {
        Diagnostic::new(
            file,
            line,
            col,
            format!("invalid value `{val}` for `{prop}`"),
            "check docs/subset-spec.md for allowed values",
        )
    };
    let p = prop.to_ascii_lowercase();
    if p.starts_with("--") {
        out.push(Decl::CustomProp(p, val.to_string()));
        return Ok(());
    }
    if val.contains("var(") {
        if !is_supported_css_prop(&p) {
            return Err(Diagnostic::new(
                file,
                line,
                col,
                format!("unsupported CSS property `{prop}`"),
                "use a supported property from docs/subset-spec.md",
            ));
        }
        out.push(Decl::PendingVar(p, val.to_string()));
        return Ok(());
    }
    match p.as_str() {
        "display" => {
            let d = match val {
                "block" => Display::Block,
                "inline" => Display::Inline,
                "inline-block" => Display::InlineBlock,
                "flex" => Display::Flex,
                "grid" => Display::Grid,
                "none" => Display::None,
                "table" => Display::Table,
                "table-row" => Display::TableRow,
                "table-cell" => Display::TableCell,
                _ => return Err(bad_val()),
            };
            out.push(Decl::Display(d));
        }
        "box-sizing" => {
            let b = match val {
                "content-box" => BoxSizing::ContentBox,
                "border-box" => BoxSizing::BorderBox,
                _ => return Err(bad_val()),
            };
            out.push(Decl::BoxSizing(b));
        }
        "width" => out.push(Decl::Width(parse_size(val).ok_or_else(bad_val)?)),
        "height" => out.push(Decl::Height(parse_size(val).ok_or_else(bad_val)?)),
        "min-width" => out.push(Decl::MinWidth(parse_size(val).ok_or_else(bad_val)?)),
        "max-width" => {
            out.push(Decl::MaxWidth(if val == "none" {
                None
            } else {
                Some(parse_size(val).ok_or_else(bad_val)?)
            }));
        }
        "min-height" => out.push(Decl::MinHeight(parse_size(val).ok_or_else(bad_val)?)),
        "max-height" => {
            out.push(Decl::MaxHeight(if val == "none" {
                None
            } else {
                Some(parse_size(val).ok_or_else(bad_val)?)
            }));
        }
        "margin" => {
            let e = parse_4_edges(val, parse_margin_val).ok_or_else(bad_val)?;
            out.push(Decl::MarginTop(e.top));
            out.push(Decl::MarginRight(e.right));
            out.push(Decl::MarginBottom(e.bottom));
            out.push(Decl::MarginLeft(e.left));
        }
        "margin-top" => out.push(Decl::MarginTop(parse_margin_val(val).ok_or_else(bad_val)?)),
        "margin-right" => out.push(Decl::MarginRight(
            parse_margin_val(val).ok_or_else(bad_val)?,
        )),
        "margin-bottom" => out.push(Decl::MarginBottom(
            parse_margin_val(val).ok_or_else(bad_val)?,
        )),
        "margin-left" => out.push(Decl::MarginLeft(parse_margin_val(val).ok_or_else(bad_val)?)),
        "padding" => {
            let e = parse_4_edges(val, Fx::parse_px).ok_or_else(bad_val)?;
            out.push(Decl::PaddingTop(e.top));
            out.push(Decl::PaddingRight(e.right));
            out.push(Decl::PaddingBottom(e.bottom));
            out.push(Decl::PaddingLeft(e.left));
        }
        "padding-top" => out.push(Decl::PaddingTop(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "padding-right" => out.push(Decl::PaddingRight(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "padding-bottom" => out.push(Decl::PaddingBottom(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "padding-left" => out.push(Decl::PaddingLeft(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "border" => {
            if val == "none" {
                out.push(Decl::BorderStyle(BorderStyle::None));
                out.push(Decl::BorderWidth(Edges::all(Fx::ZERO)));
            } else {
                let parts: Vec<&str> = val.split_whitespace().collect();
                if parts.len() != 3 {
                    return Err(bad_val());
                }
                let w = Fx::parse_px(parts[0]).ok_or_else(bad_val)?;
                let st = match parts[1] {
                    "solid" => BorderStyle::Solid,
                    "none" => BorderStyle::None,
                    _ => return Err(bad_val()),
                };
                let c = Color::parse(parts[2]).ok_or_else(bad_val)?;
                out.push(Decl::BorderWidth(Edges::all(w)));
                out.push(Decl::BorderStyle(st));
                out.push(Decl::BorderColor(c));
            }
        }
        "border-width" => {
            let e = parse_4_edges(val, Fx::parse_px).ok_or_else(bad_val)?;
            out.push(Decl::BorderWidth(e));
        }
        "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let (w, st, c) = if val == "none" || val == "0" {
                (Fx::ZERO, BorderStyle::None, Color::TRANSPARENT)
            } else {
                let parts: Vec<&str> = val.split_whitespace().collect();
                if parts.len() != 3 {
                    return Err(bad_val());
                }
                let w = Fx::parse_px(parts[0]).ok_or_else(bad_val)?;
                let st = match parts[1] {
                    "solid" => BorderStyle::Solid,
                    "none" => BorderStyle::None,
                    _ => return Err(bad_val()),
                };
                let c = Color::parse(parts[2]).ok_or_else(bad_val)?;
                (w, st, c)
            };
            match prop {
                "border-top" => out.push(Decl::BorderTopWidth(w)),
                "border-right" => out.push(Decl::BorderRightWidth(w)),
                "border-bottom" => out.push(Decl::BorderBottomWidth(w)),
                _ => out.push(Decl::BorderLeftWidth(w)),
            }
            out.push(Decl::BorderStyle(st));
            out.push(Decl::BorderColor(c));
        }
        "border-top-width" => {
            out.push(Decl::BorderTopWidth(Fx::parse_px(val).ok_or_else(bad_val)?));
        }
        "border-right-width" => {
            out.push(Decl::BorderRightWidth(
                Fx::parse_px(val).ok_or_else(bad_val)?,
            ));
        }
        "border-bottom-width" => {
            out.push(Decl::BorderBottomWidth(
                Fx::parse_px(val).ok_or_else(bad_val)?,
            ));
        }
        "border-left-width" => {
            out.push(Decl::BorderLeftWidth(
                Fx::parse_px(val).ok_or_else(bad_val)?,
            ));
        }
        "border-color" => out.push(Decl::BorderColor(Color::parse(val).ok_or_else(bad_val)?)),
        "border-style" => {
            let st = match val {
                "solid" => BorderStyle::Solid,
                "none" => BorderStyle::None,
                _ => return Err(bad_val()),
            };
            out.push(Decl::BorderStyle(st));
        }
        "flex" => {
            if val == "none" {
                out.push(Decl::FlexGrow(Fx::ZERO));
                out.push(Decl::FlexShrink(Fx::ZERO));
                out.push(Decl::FlexBasis(SizeValue::Auto));
            } else if val == "auto" {
                out.push(Decl::FlexGrow(Fx::ONE));
                out.push(Decl::FlexShrink(Fx::ONE));
                out.push(Decl::FlexBasis(SizeValue::Auto));
            } else {
                let parts: Vec<&str> = val.split_whitespace().collect();
                match parts.as_slice() {
                    [g] => {
                        let grow = Fx::parse_decimal(g).ok_or_else(bad_val)?;
                        out.push(Decl::FlexGrow(grow));
                        out.push(Decl::FlexShrink(Fx::ONE));
                        out.push(Decl::FlexBasis(SizeValue::Px(Fx::ZERO)));
                    }
                    [g, second] => {
                        let grow = Fx::parse_decimal(g).ok_or_else(bad_val)?;
                        out.push(Decl::FlexGrow(grow));
                        if let Some(sh) = Fx::parse_decimal(second) {
                            out.push(Decl::FlexShrink(sh));
                            out.push(Decl::FlexBasis(SizeValue::Px(Fx::ZERO)));
                        } else {
                            out.push(Decl::FlexShrink(Fx::ONE));
                            out.push(Decl::FlexBasis(parse_size(second).ok_or_else(bad_val)?));
                        }
                    }
                    [g, s, b] => {
                        let grow = Fx::parse_decimal(g).ok_or_else(bad_val)?;
                        let shrink = Fx::parse_decimal(s).ok_or_else(bad_val)?;
                        let basis = parse_size(b).ok_or_else(bad_val)?;
                        out.push(Decl::FlexGrow(grow));
                        out.push(Decl::FlexShrink(shrink));
                        out.push(Decl::FlexBasis(basis));
                    }
                    _ => return Err(bad_val()),
                }
            }
        }
        "flex-direction" => {
            let d = match val {
                "row" => FlexDirection::Row,
                "column" => FlexDirection::Column,
                _ => return Err(bad_val()),
            };
            out.push(Decl::FlexDirection(d));
        }
        "flex-wrap" => {
            let w = match val {
                "nowrap" => FlexWrap::NoWrap,
                "wrap" => FlexWrap::Wrap,
                _ => return Err(bad_val()),
            };
            out.push(Decl::FlexWrap(w));
        }
        "position" => {
            let pos = match val {
                "static" => Position::Static,
                "relative" => Position::Relative,
                "absolute" => Position::Absolute,
                "fixed" => Position::Fixed,
                _ => return Err(bad_val()),
            };
            out.push(Decl::Position(pos));
        }
        "top" => out.push(Decl::Top(if val == "auto" {
            None
        } else {
            Some(parse_size(val).ok_or_else(bad_val)?)
        })),
        "right" => out.push(Decl::Right(if val == "auto" {
            None
        } else {
            Some(parse_size(val).ok_or_else(bad_val)?)
        })),
        "bottom" => out.push(Decl::Bottom(if val == "auto" {
            None
        } else {
            Some(parse_size(val).ok_or_else(bad_val)?)
        })),
        "left" => out.push(Decl::Left(if val == "auto" {
            None
        } else {
            Some(parse_size(val).ok_or_else(bad_val)?)
        })),
        "z-index" => {
            let z = if val == "auto" {
                0
            } else {
                val.parse::<i32>().map_err(|_| bad_val())?
            };
            out.push(Decl::ZIndex(z));
        }
        "background" | "background-color" => {
            let c = if val == "none" {
                Color::TRANSPARENT
            } else {
                Color::parse(val).ok_or_else(bad_val)?
            };
            out.push(Decl::BackgroundColor(c));
        }
        "box-shadow" => {
            if val == "none" {
                out.push(Decl::BoxShadow(None));
            } else {
                out.push(Decl::BoxShadow(Some(
                    parse_box_shadow(val).ok_or_else(bad_val)?,
                )));
            }
        }
        "transform" => {
            let (tx, ty) = parse_transform(val).ok_or_else(bad_val)?;
            out.push(Decl::Transform(tx, ty));
        }
        "transition" => {
            let ms = parse_transition_ms(val).ok_or_else(bad_val)?;
            out.push(Decl::TransitionMs(ms));
        }
        "justify-content" => {
            let j = match val {
                "flex-start" => JustifyContent::FlexStart,
                "center" => JustifyContent::Center,
                "flex-end" => JustifyContent::FlexEnd,
                "space-between" => JustifyContent::SpaceBetween,
                _ => return Err(bad_val()),
            };
            out.push(Decl::JustifyContent(j));
        }
        "align-items" => {
            let a = match val {
                "stretch" => AlignItems::Stretch,
                "flex-start" => AlignItems::FlexStart,
                "center" => AlignItems::Center,
                "flex-end" => AlignItems::FlexEnd,
                _ => return Err(bad_val()),
            };
            out.push(Decl::AlignItems(a));
        }
        "flex-grow" => out.push(Decl::FlexGrow(Fx::parse_decimal(val).ok_or_else(bad_val)?)),
        "flex-shrink" => out.push(Decl::FlexShrink(
            Fx::parse_decimal(val).ok_or_else(bad_val)?,
        )),
        "flex-basis" => out.push(Decl::FlexBasis(parse_size(val).ok_or_else(bad_val)?)),
        "gap" => out.push(Decl::Gap(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "grid-template-columns" => {
            let tracks = parse_grid_tracks(val).ok_or_else(bad_val)?;
            out.push(Decl::GridTemplateColumns(tracks));
        }
        "overflow" => {
            let o = match val {
                "visible" => Overflow::Visible,
                "hidden" => Overflow::Hidden,
                "scroll" => Overflow::Scroll,
                _ => return Err(bad_val()),
            };
            out.push(Decl::Overflow(o));
        }
        "visibility" => {
            let v = match val {
                "visible" => Visibility::Visible,
                "hidden" => Visibility::Hidden,
                _ => return Err(bad_val()),
            };
            out.push(Decl::Visibility(v));
        }
        "color" => out.push(Decl::Color(Color::parse(val).ok_or_else(bad_val)?)),
        "opacity" => {
            let f = Fx::parse_decimal(val).ok_or_else(bad_val)?;
            let a = ((f.raw().clamp(0, 64) * 255 + 32) / 64) as u8;
            out.push(Decl::Opacity(a));
        }
        "border-radius" => out.push(Decl::BorderRadius(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "font-size" => out.push(Decl::FontSize(Fx::parse_px(val).ok_or_else(bad_val)?)),
        "cursor" => {
            let cur = match val {
                "auto" => Cursor::Auto,
                "default" => Cursor::Default,
                "pointer" => Cursor::Pointer,
                "text" => Cursor::Text,
                "not-allowed" => Cursor::NotAllowed,
                "grab" => Cursor::Grab,
                "move" => Cursor::Move,
                _ => return Err(bad_val()),
            };
            out.push(Decl::Cursor(cur));
        }
        "font-family" => {
            if val.is_empty() {
                return Err(bad_val());
            }
            out.push(Decl::FontFamily(val.to_string()));
        }
        "font-weight" => {
            let w = match val {
                "normal" | "400" => FontWeight::Normal,
                "bold" | "700" => FontWeight::Bold,
                _ => return Err(bad_val()),
            };
            out.push(Decl::FontWeight(w));
        }
        "line-height" => {
            out.push(Decl::LineHeight(if val == "normal" {
                None
            } else {
                Some(Fx::parse_px(val).ok_or_else(bad_val)?)
            }));
        }
        "text-align" => {
            let a = match val {
                "left" => TextAlign::Left,
                "center" => TextAlign::Center,
                "right" => TextAlign::Right,
                _ => return Err(bad_val()),
            };
            out.push(Decl::TextAlign(a));
        }
        "direction" => {
            let dir = match val {
                "ltr" => Direction::Ltr,
                "rtl" => Direction::Rtl,
                _ => return Err(bad_val()),
            };
            out.push(Decl::Direction(dir));
        }
        "text-decoration" => {
            let td = match val {
                "none" => TextDecoration::None,
                "underline" => TextDecoration::Underline,
                "line-through" => TextDecoration::LineThrough,
                _ => return Err(bad_val()),
            };
            out.push(Decl::TextDecoration(td));
        }
        _ => {
            return Err(Diagnostic::new(
                file,
                line,
                col,
                format!("unsupported CSS property `{prop}`"),
                "use a supported property from docs/subset-spec.md",
            ));
        }
    }
    Ok(())
}

fn matches_compound(
    doc: &Document,
    node_id: NodeId,
    el: &ElementData,
    comp: &CompoundSelector,
    state: &InteractionState,
) -> bool {
    if !comp.universal {
        if let Some(tag) = &comp.tag
            && &el.tag != tag
        {
            return false;
        }
        if let Some(id) = &comp.id
            && el.id.as_ref() != Some(id)
        {
            return false;
        }
        for cls in &comp.classes {
            if !el.classes.iter().any(|c| c == cls) {
                return false;
            }
        }
        for attr in &comp.attrs {
            match (&attr.value, doc.get_attribute(node_id, &attr.name)) {
                (None, None) => return false,
                (Some(want), Some(got)) if got != want => return false,
                (Some(_), None) => return false,
                _ => {}
            }
        }
    }
    for p in &comp.pseudos {
        let ok = match p {
            PseudoClass::Hover => state.hovered.contains(&node_id),
            PseudoClass::Focus => state.focused == Some(node_id),
            PseudoClass::Active => state.active.contains(&node_id),
            PseudoClass::Disabled => doc.get_attribute(node_id, "disabled").is_some(),
            PseudoClass::NthChild(expr) => {
                let Some(pid) = doc.node(node_id).parent else {
                    return false;
                };
                let mut pos = 0usize;
                for &cid in &doc.node(pid).children {
                    if matches!(doc.node(cid).kind, NodeKind::Element(_)) {
                        pos += 1;
                        if cid == node_id {
                            break;
                        }
                    }
                }
                if pos == 0 {
                    false
                } else {
                    match expr {
                        NthExpr::Even => pos.is_multiple_of(2),
                        NthExpr::Odd => pos % 2 == 1,
                        NthExpr::Index(n) => pos == *n,
                    }
                }
            }
        };
        if !ok {
            return false;
        }
    }
    true
}

fn matches_complex(
    doc: &Document,
    node_id: NodeId,
    sel: &ComplexSelector,
    state: &InteractionState,
) -> bool {
    // Match right-to-left
    let last_comp = sel.tail.last().map(|t| &t.1).unwrap_or(&sel.head);
    let NodeKind::Element(el) = &doc.node(node_id).kind else {
        return false;
    };
    if !matches_compound(doc, node_id, el, last_comp, state) {
        return false;
    }
    if sel.tail.is_empty() {
        return true;
    }
    let mut cur = node_id;
    for idx in (0..sel.tail.len()).rev() {
        let comb = sel.tail[idx].0;
        let target_comp = if idx == 0 {
            &sel.head
        } else {
            &sel.tail[idx - 1].1
        };
        match comb {
            Combinator::Child => {
                let Some(parent) = doc.node(cur).parent else {
                    return false;
                };
                let NodeKind::Element(pel) = &doc.node(parent).kind else {
                    return false;
                };
                if !matches_compound(doc, parent, pel, target_comp, state) {
                    return false;
                }
                cur = parent;
            }
            Combinator::Descendant => {
                let mut anc = doc.node(cur).parent;
                let mut found = None;
                while let Some(a) = anc {
                    if let NodeKind::Element(ael) = &doc.node(a).kind
                        && matches_compound(doc, a, ael, target_comp, state)
                    {
                        found = Some(a);
                        break;
                    }
                    anc = doc.node(a).parent;
                }
                match found {
                    Some(a) => cur = a,
                    None => return false,
                }
            }
        }
    }
    true
}

fn default_ua_style(tag: &str, parent_style: &ComputedStyle) -> ComputedStyle {
    let mut s = ComputedStyle {
        // Inherited properties
        color: parent_style.color,
        font_family: parent_style.font_family.clone(),
        font_size: parent_style.font_size,
        font_weight: parent_style.font_weight,
        line_height: parent_style.line_height,
        text_align: parent_style.text_align,
        visibility: parent_style.visibility,
        text_decoration: parent_style.text_decoration,
        cursor: parent_style.cursor,
        vars: parent_style.vars.clone(),
        ..ComputedStyle::default()
    };
    match tag {
        "head" | "style" | "script" | "title" | "option" | "meta" | "link" | "noscript" => {
            s.display = Display::None
        }
        "span" | "a" | "em" | "i" | "small" | "code" | "br" => s.display = Display::Inline,
        "strong" => {
            s.display = Display::Inline;
            s.font_weight = FontWeight::Bold;
        }
        "button" | "label" => s.display = Display::Inline,
        "input" | "textarea" | "select" => s.display = Display::InlineBlock,
        "table" => s.display = Display::Table,
        "tr" => s.display = Display::TableRow,
        "th" | "td" => s.display = Display::TableCell,
        "h1" => {
            s.font_size = Fx::from_int(32);
            s.font_weight = FontWeight::Bold;
        }
        "h2" => {
            s.font_size = Fx::from_int(24);
            s.font_weight = FontWeight::Bold;
        }
        "h3" => {
            s.font_size = Fx::from_int(20);
            s.font_weight = FontWeight::Bold;
        }
        _ => {}
    }
    s
}

fn apply_decl(style: &mut ComputedStyle, decl: &Decl) {
    match decl {
        Decl::Display(v) => style.display = *v,
        Decl::BoxSizing(v) => style.box_sizing = *v,
        Decl::Width(v) => style.width = *v,
        Decl::Height(v) => style.height = *v,
        Decl::MinWidth(v) => style.min_width = *v,
        Decl::MaxWidth(v) => style.max_width = *v,
        Decl::MinHeight(v) => style.min_height = *v,
        Decl::MaxHeight(v) => style.max_height = *v,
        Decl::MarginTop(v) => style.margin.top = *v,
        Decl::MarginRight(v) => style.margin.right = *v,
        Decl::MarginBottom(v) => style.margin.bottom = *v,
        Decl::MarginLeft(v) => style.margin.left = *v,
        Decl::PaddingTop(v) => style.padding.top = *v,
        Decl::PaddingRight(v) => style.padding.right = *v,
        Decl::PaddingBottom(v) => style.padding.bottom = *v,
        Decl::PaddingLeft(v) => style.padding.left = *v,
        Decl::BorderWidth(v) => style.border_width = *v,
        Decl::BorderTopWidth(v) => style.border_width.top = *v,
        Decl::BorderRightWidth(v) => style.border_width.right = *v,
        Decl::BorderBottomWidth(v) => style.border_width.bottom = *v,
        Decl::BorderLeftWidth(v) => style.border_width.left = *v,
        Decl::BorderColor(v) => style.border_color = *v,
        Decl::BorderStyle(v) => style.border_style = *v,
        Decl::FlexDirection(v) => style.flex_direction = *v,
        Decl::FlexWrap(v) => style.flex_wrap = *v,
        Decl::JustifyContent(v) => style.justify_content = *v,
        Decl::AlignItems(v) => style.align_items = *v,
        Decl::FlexGrow(v) => style.flex_grow = *v,
        Decl::FlexShrink(v) => style.flex_shrink = *v,
        Decl::GridTemplateColumns(v) => style.grid_template_columns = v.clone(),
        Decl::FlexBasis(v) => style.flex_basis = *v,
        Decl::Gap(v) => style.gap = *v,
        Decl::Position(v) => style.position = *v,
        Decl::Top(v) => style.top = *v,
        Decl::Right(v) => style.right = *v,
        Decl::Bottom(v) => style.bottom = *v,
        Decl::Left(v) => style.left = *v,
        Decl::ZIndex(v) => style.z_index = *v,
        Decl::BoxShadow(v) => style.box_shadow = *v,
        Decl::Transform(tx, ty) => {
            style.translate_x = *tx;
            style.translate_y = *ty;
        }
        Decl::TransitionMs(ms) => style.transition_ms = *ms,
        Decl::CustomProp(k, v) => {
            style.vars.insert(k.clone(), v.clone());
        }
        Decl::PendingVar(prop, raw_val) => {
            if let Some(resolved) = resolve_css_vars(raw_val, &style.vars) {
                let mut tmp = Vec::new();
                if parse_declaration(prop, &resolved, "var()", 1, 1, &mut tmp).is_ok() {
                    for d in &tmp {
                        apply_decl(style, d);
                    }
                }
            }
        }
        Decl::Overflow(v) => style.overflow = *v,
        Decl::Visibility(v) => style.visibility = *v,
        Decl::BackgroundColor(v) => style.background_color = *v,
        Decl::Color(v) => style.color = *v,
        Decl::Opacity(v) => style.opacity = *v,
        Decl::BorderRadius(v) => style.border_radius = *v,
        Decl::FontFamily(v) => style.font_family = Some(v.clone()),
        Decl::FontSize(v) => style.font_size = *v,
        Decl::FontWeight(v) => style.font_weight = *v,
        Decl::LineHeight(v) => style.line_height = *v,
        Decl::TextAlign(v) => style.text_align = *v,
        Decl::Direction(v) => style.direction = *v,
        Decl::TextDecoration(v) => style.text_decoration = *v,
        Decl::Cursor(v) => style.cursor = *v,
    }
}

/// Return all `(selector, specificity)` pairs matching `node_id` in cascade order.
pub fn matched_rules(
    doc: &Document,
    node_id: NodeId,
    sheets: &[Stylesheet],
    state: &InteractionState,
) -> Vec<(String, Specificity)> {
    let mut out = Vec::new();
    for sheet in sheets {
        for rule in &sheet.rules {
            if rule
                .media
                .as_ref()
                .is_some_and(|mq| !mq.matches(state.viewport_width))
            {
                continue;
            }
            for sel in &rule.selectors {
                if matches_complex(doc, node_id, sel, state) {
                    out.push((sel.to_selector_string(), sel.specificity()));
                }
            }
        }
    }
    out
}

impl CompoundSelector {
    fn to_selector_string(&self) -> String {
        let mut s = String::new();
        if self.universal {
            s.push('*');
        } else if let Some(t) = &self.tag {
            s.push_str(t);
        }
        if let Some(id) = &self.id {
            s.push('#');
            s.push_str(id);
        }
        for c in &self.classes {
            s.push('.');
            s.push_str(c);
        }
        for a in &self.attrs {
            if let Some(v) = &a.value {
                s.push_str(&format!("[{}=\"{}\"]", a.name, v));
            } else {
                s.push_str(&format!("[{}]", a.name));
            }
        }
        for p in &self.pseudos {
            match p {
                PseudoClass::Hover => s.push_str(":hover"),
                PseudoClass::Focus => s.push_str(":focus"),
                PseudoClass::Active => s.push_str(":active"),
                PseudoClass::Disabled => s.push_str(":disabled"),
                PseudoClass::NthChild(NthExpr::Even) => s.push_str(":nth-child(even)"),
                PseudoClass::NthChild(NthExpr::Odd) => s.push_str(":nth-child(odd)"),
                PseudoClass::NthChild(NthExpr::Index(n)) => s.push_str(&format!(":nth-child({n})")),
            }
        }
        s
    }
}

impl ComplexSelector {
    pub fn to_selector_string(&self) -> String {
        let mut s = self.head.to_selector_string();
        for (comb, comp) in &self.tail {
            match comb {
                Combinator::Descendant => s.push(' '),
                Combinator::Child => s.push_str(" > "),
            }
            s.push_str(&comp.to_selector_string());
        }
        s
    }
}

/// Compute styles for the entire document.
pub fn cascade(
    doc: &Document,
    sheets: &[Stylesheet],
    state: &InteractionState,
) -> Vec<ComputedStyle> {
    let mut styles = vec![ComputedStyle::default(); doc.nodes.len()];
    compute_node_style(
        doc,
        doc.root,
        sheets,
        state,
        &ComputedStyle::default(),
        &mut styles,
        false,
    );
    styles
}

/// Recompute styles only for nodes marked `dirty.style`.
pub fn restyle_dirty(
    doc: &Document,
    sheets: &[Stylesheet],
    state: &InteractionState,
    styles: &mut Vec<ComputedStyle>,
) {
    if styles.len() != doc.nodes.len() {
        *styles = cascade(doc, sheets, state);
        return;
    }
    compute_node_style(
        doc,
        doc.root,
        sheets,
        state,
        &ComputedStyle::default(),
        styles,
        true,
    );
}

fn compute_node_style(
    doc: &Document,
    node_id: NodeId,
    sheets: &[Stylesheet],
    state: &InteractionState,
    parent_style: &ComputedStyle,
    styles: &mut [ComputedStyle],
    dirty_only: bool,
) {
    let node = doc.node(node_id);
    if !dirty_only || node.dirty.style {
        styles[node_id.0] = match &node.kind {
            NodeKind::Document => ComputedStyle::default(),
            NodeKind::Text(_) => ComputedStyle {
                color: parent_style.color,
                font_size: parent_style.font_size,
                font_weight: parent_style.font_weight,
                line_height: parent_style.line_height,
                text_align: parent_style.text_align,
                direction: parent_style.direction,
                visibility: parent_style.visibility,
                display: Display::Inline,
                ..ComputedStyle::default()
            },
            NodeKind::Element(el) => {
                let mut s = default_ua_style(&el.tag, parent_style);
                s.direction = parent_style.direction;
                if let Some(d) = el.attrs.get("dir") {
                    match d.as_str() {
                        "rtl" => s.direction = Direction::Rtl,
                        "ltr" => s.direction = Direction::Ltr,
                        _ => {}
                    }
                }
                if el.tag == "dialog" && !el.attrs.contains_key("open") {
                    s.display = Display::None;
                }
                let mut matched: Vec<(Specificity, usize, &[Decl])> = Vec::new();
                let mut order = 0usize;
                for sheet in sheets {
                    for rule in &sheet.rules {
                        if rule
                            .media
                            .as_ref()
                            .is_some_and(|mq| !mq.matches(state.viewport_width))
                        {
                            continue;
                        }
                        let mut best_spec: Option<Specificity> = None;
                        for sel in &rule.selectors {
                            if matches_complex(doc, node_id, sel, state) {
                                let sp = sel.specificity();
                                best_spec = Some(match best_spec {
                                    Some(prev) if prev >= sp => prev,
                                    _ => sp,
                                });
                            }
                        }
                        if let Some(sp) = best_spec {
                            matched.push((sp, order, &rule.declarations));
                        }
                        order += 1;
                    }
                }
                matched.sort_by_key(|(sp, ord, _)| (*sp, *ord));
                for (_, _, decls) in matched {
                    for d in decls {
                        apply_decl(&mut s, d);
                    }
                }
                if !el.inline_styles.is_empty() {
                    let mut inline_decls = Vec::new();
                    for (prop, val) in &el.inline_styles {
                        let _ = parse_declaration(prop, val, "el.style", 1, 1, &mut inline_decls);
                    }
                    for d in &inline_decls {
                        apply_decl(&mut s, d);
                    }
                }
                if s.border_style == BorderStyle::None {
                    s.border_width = Edges::all(Fx::ZERO);
                }
                s
            }
        };
    }

    let my_style = styles[node_id.0].clone();
    for &c in &node.children {
        compute_node_style(doc, c, sheets, state, &my_style, styles, dirty_only);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::parse_html;

    #[test]
    fn specificity_and_cascade() {
        let doc = parse_html(
            "t.html",
            "<html><head><style>#a { color: red; } .b { color: blue; } div { color: green; }</style></head><body><div id=\"a\" class=\"b\">x</div></body></html>",
        )
        .unwrap();
        let sheet = parse_css("t.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let styles = cascade(&doc, &[sheet], &InteractionState::default());
        let a = doc.get_element_by_id("a").unwrap();
        assert_eq!(styles[a.0].color, Color::rgb(255, 0, 0));
    }

    #[test]
    fn rejects_unsupported_property() {
        let err = parse_css("t.css", "div { float: left; }", 1).unwrap_err();
        assert!(err.reason.contains("unsupported CSS property"));
    }

    #[test]
    fn matched_rules_reports_selectors_and_specificity() {
        let doc = parse_html(
            "t.html",
            "<html><head><style>div.card { padding: 8px; } #main { color: black; }</style></head><body><div id=\"main\" class=\"card\">x</div></body></html>",
        )
        .unwrap();
        let sheet = parse_css("t.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let main = doc.get_element_by_id("main").unwrap();
        let rules = matched_rules(&doc, main, &[sheet], &InteractionState::default());
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].0, "div.card");
        assert_eq!(rules[1].0, "#main");
        assert!(rules[1].1 > rules[0].1);
    }

    #[test]
    fn supports_font_family_cursor_flex_em_rem_media_and_inline_styles() {
        let mut doc = parse_html(
            "t.html",
            r#"<html><head><style>
                body { font-family: "Helvetica Neue", sans-serif; cursor: pointer; }
                .item { flex: 1; padding: 1.5rem; margin-left: 2em; }
                @media (max-width: 500px) { .item { padding: 4px; } }
            </style></head><body><div id="it" class="item">x</div></body></html>"#,
        )
        .unwrap();
        let sheet = parse_css("t.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let it = doc.get_element_by_id("it").unwrap();

        let wide = cascade(&doc, &[sheet.clone()], &InteractionState::default());
        assert_eq!(wide[it.0].cursor, Cursor::Pointer);
        assert_eq!(wide[it.0].flex_grow, Fx::ONE);
        assert_eq!(wide[it.0].padding.top, Fx::from_int(24));
        assert_eq!(wide[it.0].margin.left, MarginValue::Px(Fx::from_int(32)));

        let narrow_state = InteractionState {
            viewport_width: Fx::from_int(400),
            ..InteractionState::default()
        };
        let narrow = cascade(&doc, &[sheet.clone()], &narrow_state);
        assert_eq!(narrow[it.0].padding.top, Fx::from_int(4));

        doc.set_inline_style(it, "display", "none");
        let styled = cascade(&doc, &[sheet], &InteractionState::default());
        assert_eq!(styled[it.0].display, Display::None);
    }

    #[test]
    fn attr_and_nth_child_selectors() {
        let doc = parse_html(
            "s.html",
            r#"<html><head><style>
                input[type="text"] { padding: 6px; }
                li:nth-child(even) { color: red; }
                li:nth-child(1) { color: blue; }
            </style></head><body>
                <input id="inp" type="text">
                <ul><li id="l1">1</li><li id="l2">2</li></ul>
            </body></html>"#,
        )
        .unwrap();
        let sheet = parse_css("s.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
        let styles = cascade(&doc, &[sheet], &InteractionState::default());
        assert_eq!(
            styles[doc.get_element_by_id("inp").unwrap().0].padding.top,
            Fx::from_int(6)
        );
        assert_eq!(
            styles[doc.get_element_by_id("l1").unwrap().0].color,
            Color::rgb(0, 0, 255)
        );
        assert_eq!(
            styles[doc.get_element_by_id("l2").unwrap().0].color,
            Color::rgb(255, 0, 0)
        );
    }
}
