use std::fmt;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// 26.6 fixed-point number (1/64 px). No floats anywhere in layout or rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Fx(pub i32);

impl Fx {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(64);
    pub const SCALE: i32 = 64;

    #[inline]
    pub const fn from_int(v: i32) -> Self {
        Self(v.saturating_mul(Self::SCALE))
    }

    #[inline]
    pub const fn from_raw(raw: i32) -> Self {
        Self(raw)
    }

    #[inline]
    pub const fn raw(self) -> i32 {
        self.0
    }

    #[inline]
    pub const fn to_int_floor(self) -> i32 {
        self.0.div_euclid(Self::SCALE)
    }

    #[inline]
    pub const fn to_int_round(self) -> i32 {
        (self.0.saturating_add(32)).div_euclid(Self::SCALE)
    }

    #[inline]
    pub const fn to_int_ceil(self) -> i32 {
        (self.0.saturating_add(63)).div_euclid(Self::SCALE)
    }

    #[inline]
    pub const fn mul_int(self, rhs: i32) -> Self {
        Self(self.0.saturating_mul(rhs))
    }

    #[inline]
    pub const fn div_int(self, rhs: i32) -> Self {
        if rhs == 0 {
            Self(0)
        } else {
            Self(self.0 / rhs)
        }
    }

    #[inline]
    pub const fn mul_fx(self, rhs: Self) -> Self {
        Self(((self.0 as i64 * rhs.0 as i64) / Self::SCALE as i64) as i32)
    }

    #[inline]
    pub const fn div_fx(self, rhs: Self) -> Self {
        if rhs.0 == 0 {
            Self(0)
        } else {
            Self(((self.0 as i64 * Self::SCALE as i64) / rhs.0 as i64) as i32)
        }
    }

    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    /// Parse integer or decimal length (`px`, `em`, `rem`, or `0`) into 26.6 fixed-point.
    pub fn parse_px(s: &str) -> Option<Self> {
        let s = s.trim();
        if s == "0" {
            return Some(Self::ZERO);
        }
        if let Some(num) = s.strip_suffix("px") {
            return Self::parse_decimal(num);
        }
        if let Some(num) = s.strip_suffix("rem").or_else(|| s.strip_suffix("em")) {
            let dec = Self::parse_decimal(num)?;
            return Some(Self(dec.0.saturating_mul(16)));
        }
        None
    }

    /// Parse decimal number (up to 4 fractional digits) into 26.6 fixed-point.
    pub fn parse_decimal(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = s.strip_prefix('+') {
            (false, r)
        } else {
            (false, s)
        };
        if rest.is_empty() {
            return None;
        }
        let (int_part, frac_part) = match rest.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (rest, None),
        };
        if int_part.is_empty() && frac_part.is_none() {
            return None;
        }
        let whole: i64 = if int_part.is_empty() {
            0
        } else {
            int_part.parse().ok()?
        };
        let mut frac_scaled: i64 = 0;
        if let Some(f) = frac_part {
            if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let mut denom: i64 = 1;
            let mut numer: i64 = 0;
            for &b in f.as_bytes().iter().take(4) {
                numer = numer * 10 + (b - b'0') as i64;
                denom *= 10;
            }
            frac_scaled = (numer * Self::SCALE as i64 + denom / 2) / denom;
        }
        let raw = whole
            .checked_mul(Self::SCALE as i64)?
            .checked_add(frac_scaled)?;
        let raw = if neg { -raw } else { raw };
        i32::try_from(raw).ok().map(Self)
    }
}

impl Add for Fx {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Fx {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_add(rhs.0);
    }
}

impl Sub for Fx {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl SubAssign for Fx {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_sub(rhs.0);
    }
}

impl Neg for Fx {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

impl fmt::Display for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let neg = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let whole = abs / 64;
        let rem = abs % 64;
        if neg {
            write!(f, "-")?;
        }
        if rem == 0 {
            write!(f, "{whole}")
        } else {
            // Print exact 1/64ths as decimal up to 2 digits if clean, or whole.rem/64
            let hundredths = (rem * 100 + 32) / 64;
            write!(f, "{whole}.{hundredths:02}")
        }
    }
}

/// sRGB 8-bit RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        match s {
            "black" => return Some(Self::BLACK),
            "white" => return Some(Self::WHITE),
            "red" => return Some(Self::rgb(255, 0, 0)),
            "green" => return Some(Self::rgb(0, 128, 0)),
            "blue" => return Some(Self::rgb(0, 0, 255)),
            "gray" | "grey" => return Some(Self::rgb(128, 128, 128)),
            "transparent" => return Some(Self::TRANSPARENT),
            _ => {}
        }
        if let Some(hex) = s.strip_prefix('#') {
            return parse_hex_color(hex);
        }
        if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 3 {
                return Some(Self::rgb(
                    parts[0].parse().ok()?,
                    parts[1].parse().ok()?,
                    parts[2].parse().ok()?,
                ));
            }
        }
        if let Some(inner) = s.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 4 {
                let a_fx = Fx::parse_decimal(parts[3])?;
                let a = ((a_fx.raw().clamp(0, 64) * 255 + 32) / 64) as u8;
                return Some(Self::rgba(
                    parts[0].parse().ok()?,
                    parts[1].parse().ok()?,
                    parts[2].parse().ok()?,
                    a,
                ));
            }
        }
        None
    }
}

fn parse_hex_color(hex: &str) -> Option<Color> {
    let b = hex.as_bytes();
    let hex_nibble = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    let hex_byte =
        |hi: u8, lo: u8| -> Option<u8> { Some((hex_nibble(hi)? << 4) | hex_nibble(lo)?) };
    match b.len() {
        3 => Some(Color::rgb(
            hex_nibble(b[0])? * 17,
            hex_nibble(b[1])? * 17,
            hex_nibble(b[2])? * 17,
        )),
        6 => Some(Color::rgb(
            hex_byte(b[0], b[1])?,
            hex_byte(b[2], b[3])?,
            hex_byte(b[4], b[5])?,
        )),
        8 => Some(Color::rgba(
            hex_byte(b[0], b[1])?,
            hex_byte(b[2], b[3])?,
            hex_byte(b[4], b[5])?,
            hex_byte(b[6], b[7])?,
        )),
        _ => None,
    }
}
