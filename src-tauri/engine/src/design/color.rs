//! Colours as CSS writes them, and how well one can be read on another.

/// Red, green, blue and opacity, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f64; 4]);

pub const WHITE: Color = Color([1.0, 1.0, 1.0, 1.0]);
pub const BLACK: Color = Color([0.0, 0.0, 0.0, 1.0]);

/// The names people and models really use. An unknown name is no colour, and nothing is said about it.
const NAMES: [(&str, u32); 49] = [
    ("black", 0x000000),
    ("white", 0xffffff),
    ("gray", 0x808080),
    ("grey", 0x808080),
    ("silver", 0xc0c0c0),
    ("darkgray", 0xa9a9a9),
    ("darkgrey", 0xa9a9a9),
    ("lightgray", 0xd3d3d3),
    ("lightgrey", 0xd3d3d3),
    ("dimgray", 0x696969),
    ("gainsboro", 0xdcdcdc),
    ("whitesmoke", 0xf5f5f5),
    ("slategray", 0x708090),
    ("lightslategray", 0x778899),
    ("darkslategray", 0x2f4f4f),
    ("red", 0xff0000),
    ("darkred", 0x8b0000),
    ("crimson", 0xdc143c),
    ("firebrick", 0xb22222),
    ("tomato", 0xff6347),
    ("coral", 0xff7f50),
    ("salmon", 0xfa8072),
    ("orange", 0xffa500),
    ("darkorange", 0xff8c00),
    ("gold", 0xffd700),
    ("yellow", 0xffff00),
    ("beige", 0xf5f5dc),
    ("ivory", 0xfffff0),
    ("brown", 0xa52a2a),
    ("green", 0x008000),
    ("darkgreen", 0x006400),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("forestgreen", 0x228b22),
    ("seagreen", 0x2e8b57),
    ("olive", 0x808000),
    ("teal", 0x008080),
    ("cyan", 0x00ffff),
    ("aqua", 0x00ffff),
    ("skyblue", 0x87ceeb),
    ("dodgerblue", 0x1e90ff),
    ("steelblue", 0x4682b4),
    ("royalblue", 0x4169e1),
    ("blue", 0x0000ff),
    ("navy", 0x000080),
    ("indigo", 0x4b0082),
    ("purple", 0x800080),
    ("magenta", 0xff00ff),
    ("pink", 0xffc0cb),
];

impl Color {
    fn from_hex(n: u32) -> Self {
        let part = |shift: u32| f64::from(n >> shift & 0xff) / 255.0;
        Self([part(16), part(8), part(0), 1.0])
    }

    /// `None` for everything that is not a plain colour, such as `var(…)` or `currentColor`.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        if text == "transparent" {
            return Some(Self([0.0; 4]));
        }
        if let Some(hex) = text.strip_prefix('#') {
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let long = match hex.len() {
                3 | 4 => hex.chars().flat_map(|c| [c, c]).collect(),
                6 | 8 => hex.to_string(),
                _ => return None,
            };
            let mut color = Self::from_hex(u32::from_str_radix(&long[..6], 16).ok()?);
            if long.len() == 8 {
                color.0[3] = f64::from(u8::from_str_radix(&long[6..], 16).ok()?) / 255.0;
            }
            return Some(color);
        }
        if let Some((name, rest)) = text.split_once('(') {
            return function(name, rest.strip_suffix(')')?);
        }
        let found = NAMES.iter().find(|(name, _)| *name == text)?;
        Some(Self::from_hex(found.1))
    }

    /// This colour painted on another one.
    pub fn over(self, below: Self) -> Self {
        let (a, b) = (self.0, below.0);
        let mix = |n: usize| a[n] * a[3] + b[n] * (1.0 - a[3]);
        Self([mix(0), mix(1), mix(2), a[3] + b[3] * (1.0 - a[3])])
    }

    fn light(self) -> f64 {
        let line = |c: f64| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * line(self.0[0]) + 0.7152 * line(self.0[1]) + 0.0722 * line(self.0[2])
    }

    /// From 1 to 21, as WCAG counts it. Both must be opaque.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.light(), other.light());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The closest colour of the same hue that can be read on `below`.
    pub fn readable_on(self, below: Self, wanted: f64) -> Self {
        let end = if WHITE.contrast(below) > BLACK.contrast(below) {
            WHITE
        } else {
            BLACK
        };
        (0..=50)
            .map(|n| {
                let part = f64::from(n) / 50.0;
                let mix = |c: usize| self.0[c] + (end.0[c] - self.0[c]) * part;
                // What the person will see is rounded, so the check has to be too.
                Self([0, 1, 2, 3].map(|c| (mix(c) * 255.0).round() / 255.0))
            })
            .find(|c| c.contrast(below) >= wanted)
            .unwrap_or(end)
    }

    /// Hue in degrees, or `None` for a grey, which has none to speak of.
    pub fn hue(self) -> Option<f64> {
        let [r, g, b, _] = self.0;
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let range = most - least;
        if range < 0.16 {
            return None;
        }
        let sixth = if most == r {
            ((g - b) / range).rem_euclid(6.0)
        } else if most == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
        Some(sixth * 60.0)
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [r, g, b, _] = self.0.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

fn function(name: &str, inside: &str) -> Option<Color> {
    let parts: Vec<&str> = inside
        .split([',', '/', ' ', '\n', '\t'])
        .filter(|p| !p.is_empty())
        .collect();
    // `rgb(from …)`, `calc()` and the like are more than this reads.
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    // A percentage becomes a share of `whole`.
    let number = |n: usize, whole: f64| -> Option<f64> {
        let part = parts[n];
        match part.strip_suffix('%') {
            Some(p) => Some(p.parse::<f64>().ok()? / 100.0 * whole),
            None => part.trim_end_matches("deg").parse().ok(),
        }
    };
    let alpha = if parts.len() == 4 {
        number(3, 1.0)?
    } else {
        1.0
    };
    let rgb = match name {
        "rgb" | "rgba" => [0, 1, 2].map(|n| number(n, 255.0).map(|v| v / 255.0)),
        "hsl" | "hsla" => {
            let (h, s, l) = (
                number(0, 360.0)?,
                number(1, 100.0)? / 100.0,
                number(2, 100.0)? / 100.0,
            );
            [0.0, 8.0, 4.0].map(|n: f64| {
                let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
                Some(l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
            })
        }
        "oklch" | "oklab" => {
            let (l, x, y) = (number(0, 1.0)?, number(1, 0.4)?, number(2, 0.4)?);
            let (a, b) = if name == "oklab" {
                (x, y)
            } else {
                (x * y.to_radians().cos(), x * y.to_radians().sin())
            };
            oklab(l, a, b).map(Some)
        }
        _ => return None,
    };
    Some(Color([
        rgb[0]?.clamp(0.0, 1.0),
        rgb[1]?.clamp(0.0, 1.0),
        rgb[2]?.clamp(0.0, 1.0),
        alpha.clamp(0.0, 1.0),
    ]))
}

/// After Björn Ottosson's description of Oklab.
fn oklab(l: f64, a: f64, b: f64) -> [f64; 3] {
    let cube = |x: f64| x * x * x;
    let x = cube(l + 0.396_337_777_4 * a + 0.215_803_757_3 * b);
    let y = cube(l - 0.105_561_345_8 * a - 0.063_854_172_8 * b);
    let z = cube(l - 0.089_484_177_5 * a - 1.291_485_548 * b);
    let line = [
        4.076_741_662_1 * x - 3.307_711_591_3 * y + 0.230_969_929_2 * z,
        -1.268_438_004_6 * x + 2.609_757_401_1 * y - 0.341_319_396_5 * z,
        -0.004_196_086_3 * x - 0.703_418_614_7 * y + 1.707_614_701 * z,
    ];
    line.map(|c| {
        if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_css_can_write() {
        for (text, hex) in [
            ("#fff", "#ffffff"),
            ("#12345680", "#123456"),
            ("rgb(255 0 0 / 50%)", "#ff0000"),
            ("rgba(0, 128, 255, .4)", "#0080ff"),
            ("hsl(210, 50%, 40%)", "#336699"),
            ("oklch(0.628 0.2577 29.23)", "#ff0000"),
            ("oklch(62.8% 0.2577 29.23deg)", "#ff0000"),
            ("Teal", "#008080"),
        ] {
            let color = Color::read(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(color.to_string(), hex, "{text}");
        }
        for text in [
            "var(--a)",
            "currentColor",
            "#12",
            "#ééé",
            "rgb(from red r g b)",
            "url(a)",
            "",
        ] {
            assert_eq!(Color::read(text), None, "{text}");
        }
    }

    #[test]
    fn finds_the_closest_readable_colour() {
        let grey = Color::read("#999").unwrap();
        assert!((grey.contrast(WHITE) - 2.85).abs() < 0.01);
        assert!((BLACK.contrast(WHITE) - 21.0).abs() < 0.01);
        let better = grey.readable_on(WHITE, 4.5);
        assert!(
            better.contrast(WHITE) >= 4.5 && better.contrast(WHITE) < 5.0,
            "{better}"
        );
        // The printed colour must pass too, because the model copies it.
        assert!(Color::read(&better.to_string()).unwrap().contrast(WHITE) >= 4.5);
        for below in ["#777", "#1d4ed8", "#101010", "#fde047"] {
            let below = Color::read(below).unwrap();
            assert!(below.readable_on(below, 4.5).contrast(below) >= 4.5);
        }
        assert_eq!(BLACK.hue(), None);
        assert!((Color::read("#00f").unwrap().hue().unwrap() - 240.0).abs() < 1.0);
    }
}
