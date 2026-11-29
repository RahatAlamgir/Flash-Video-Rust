//! Colours written as "#rrggbb".

use tiny_skia::Color;

/// Red, green and blue of "#rrggbb" (short or broken text gives what can be read, the rest black).
pub fn parse_hex(text: &str) -> (u8, u8, u8) {
    let digits: String = text.trim().trim_start_matches('#').chars().chain("000000".chars()).take(6).collect();
    let n = u32::from_str_radix(&digits, 16).unwrap_or(0);
    (((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8)
}

pub fn color(text: &str, alpha: f64) -> Color {
    let (r, g, b) = parse_hex(text);
    Color::from_rgba8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hex_colours() {
        assert_eq!(parse_hex("#ff8000"), (255, 128, 0));
        assert_eq!(parse_hex("FF8000"), (255, 128, 0));
        assert_eq!(parse_hex("#fff"), (255, 240, 0), "short text is padded with zeros: fff000");
        assert_eq!(parse_hex("nonsense"), (0, 0, 0));
        assert_eq!(parse_hex(""), (0, 0, 0));
    }
}
