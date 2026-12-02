//! JavaScript string semantics some ported TypeScript relied on: a UTF-16 tail, `String.prototype.trim` and `String(number)`.

fn is_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

pub fn trim(s: &str) -> &str {
    s.trim_matches(is_ws)
}

/// `s.slice(-n)`.
pub fn tail(s: &str, n: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(n)..])
}

pub fn js_num(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e21 {
        format!("{}", x as i128)
    } else {
        format!("{x}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_javascript_whitespace_when_trimmed_then_a_non_breaking_space_and_a_byte_order_mark_go_too() {
        assert_eq!(trim("\u{a0}\u{feff} x y \u{2028}"), "x y");
    }

    #[test]
    fn given_a_string_with_an_astral_character_when_the_tail_is_taken_then_it_counts_utf16_units_like_slice() {
        assert_eq!(tail("a\u{1F600}", 2), "\u{1F600}");
        assert_eq!(tail("abc", 10), "abc");
        assert_eq!(tail("a\u{1F600}", 1), "\u{FFFD}");
    }

    #[test]
    fn given_numbers_when_printed_then_whole_ones_have_no_decimal_point_as_in_javascript() {
        assert_eq!((js_num(3.0), js_num(-0.0), js_num(1.5)), ("3".to_string(), "0".to_string(), "1.5".to_string()));
    }
}
