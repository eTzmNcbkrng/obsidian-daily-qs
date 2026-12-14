//! Subset of moment.js date tokens used by Obsidian daily notes.

use chrono::{Datelike, NaiveDate};

/// Format `date` with a moment-style pattern.
///
/// Supported tokens (longest match first): `YYYY`, `YY`, `MMMM`, `MMM`, `MM`,
/// `M`, `dddd`, `ddd`, `DD`, `D`. Literal text is preserved.
///
/// Literal text follows moment.js escaping, and tokens are never matched
/// inside it:
///
/// - `[...]` copies everything up to the next `]` verbatim. Runs do not nest,
///   so `[[x]]` renders as `[x]`: the first `]` closes the run and the
///   remaining `]` is ordinary text.
/// - `\` escapes exactly the next character (`YYYY\MM` is the year, a
///   literal `M`, then the month). A trailing `\` is a literal backslash.
/// - An unterminated `[` makes the rest of the pattern literal. A half-typed
///   format such as `YYYY/[Daily` then still resolves to a usable path
///   instead of failing the whole lookup.
pub fn format_moment(pattern: &str, date: NaiveDate) -> Result<String, String> {
    if pattern.is_empty() {
        return Err("format is empty".into());
    }
    let mut out = String::with_capacity(pattern.len() + 8);
    let bytes = pattern.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // `[` and `\` are ASCII, so slicing right after them stays on a char
        // boundary, and the escaped character is advanced by its full width.
        if let Some(after) = pattern[i..].strip_prefix('[') {
            match after.find(']') {
                Some(end) => {
                    out.push_str(&after[..end]);
                    i += 1 + end + 1;
                }
                None => {
                    // Unterminated: the remainder is literal (see above).
                    out.push_str(after);
                    i = bytes.len();
                }
            }
            continue;
        }
        if let Some(after) = pattern[i..].strip_prefix('\\') {
            match after.chars().next() {
                Some(escaped) => {
                    out.push(escaped);
                    i += 1 + escaped.len_utf8();
                }
                None => {
                    out.push('\\');
                    i += 1;
                }
            }
            continue;
        }
        if let Some((token, len)) = match_token(&pattern[i..]) {
            out.push_str(&render_token(token, date)?);
            i += len;
            continue;
        }
        out.push(pattern[i..].chars().next().unwrap());
        i += pattern[i..].chars().next().unwrap().len_utf8();
    }
    Ok(out)
}

fn match_token(rest: &str) -> Option<(&'static str, usize)> {
    const TOKENS: &[&str] = &[
        "YYYY", "MMMM", "dddd", "ddd", "MMM", "YY", "MM", "DD", "M", "D",
    ];
    for token in TOKENS {
        if rest.starts_with(token) {
            return Some((token, token.len()));
        }
    }
    None
}

fn render_token(token: &str, date: NaiveDate) -> Result<String, String> {
    Ok(match token {
        "YYYY" => format!("{:04}", date.year()),
        "YY" => format!("{:02}", date.year() % 100),
        "MMMM" => month_name(date.month())?.to_string(),
        "MMM" => month_name(date.month())?[..3].to_string(),
        "MM" => format!("{:02}", date.month()),
        "M" => date.month().to_string(),
        "DD" => format!("{:02}", date.day()),
        "D" => date.day().to_string(),
        "dddd" => weekday_name(date)?.to_string(),
        "ddd" => weekday_name(date)?[..3].to_string(),
        other => return Err(format!("unsupported token {other}")),
    })
}

fn month_name(month: u32) -> Result<&'static str, String> {
    Ok(match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => return Err(format!("invalid month {month}")),
    })
}

fn weekday_name(date: NaiveDate) -> Result<&'static str, String> {
    Ok(match date.weekday().num_days_from_monday() {
        0 => "Monday",
        1 => "Tuesday",
        2 => "Wednesday",
        3 => "Thursday",
        4 => "Friday",
        5 => "Saturday",
        6 => "Sunday",
        _ => return Err("invalid weekday".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_default_iso() {
        let d = NaiveDate::from_ymd_opt(2026, 8, 20).unwrap();
        assert_eq!(format_moment("YYYY-MM-DD", d).unwrap(), "2026-08-20");
    }

    #[test]
    fn formats_nested_folders() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        assert_eq!(
            format_moment("YYYY/MMMM/YYYY-MMM-DD", d).unwrap(),
            "2026/January/2026-Jan-05"
        );
    }

    #[test]
    fn formats_weekday() {
        let d = NaiveDate::from_ymd_opt(2026, 8, 20).unwrap(); // Thursday
        assert_eq!(format_moment("dddd", d).unwrap(), "Thursday");
        assert_eq!(format_moment("ddd", d).unwrap(), "Thu");
    }

    fn dec14() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 14).unwrap() // Monday
    }

    #[test]
    fn bracket_literal_folder_is_not_tokenised() {
        assert_eq!(
            format_moment("YYYY/[Daily]/MM/YYYY-MM-DD", dec14()).unwrap(),
            "2026/Daily/12/2026-12-14"
        );
    }

    #[test]
    fn bracket_literal_single_token_letter() {
        assert_eq!(format_moment("YYYY/[A]/MM", dec14()).unwrap(), "2026/A/12");
    }

    #[test]
    fn bracketed_token_names_stay_literal() {
        assert_eq!(
            format_moment("[YYYY]-[MM]-[DD]", dec14()).unwrap(),
            "YYYY-MM-DD"
        );
    }

    #[test]
    fn backslash_escapes_exactly_one_character() {
        // `\M` is a literal `M`; the second `M` is still the month token, so
        // this is "2026" + "M" + "12", matching moment.js.
        assert_eq!(format_moment(r"YYYY\MM", dec14()).unwrap(), "2026M12");
        // Escaping both makes the whole tail literal.
        assert_eq!(format_moment(r"YYYY\M\M", dec14()).unwrap(), "2026MM");
    }

    #[test]
    fn escaped_backslash_is_a_literal_backslash() {
        assert_eq!(format_moment(r"YYYY\\MM", dec14()).unwrap(), r"2026\12");
    }

    #[test]
    fn trailing_backslash_is_literal() {
        assert_eq!(format_moment(r"YYYY\", dec14()).unwrap(), r"2026\");
    }

    #[test]
    fn bracket_runs_do_not_nest() {
        assert_eq!(format_moment("[[x]] YYYY", dec14()).unwrap(), "[x] 2026");
    }

    #[test]
    fn unterminated_bracket_makes_the_rest_literal() {
        assert_eq!(format_moment("YYYY/[Daily", dec14()).unwrap(), "2026/Daily");
    }

    #[test]
    fn bracket_literal_next_to_weekday_token() {
        assert_eq!(
            format_moment("[Woche] dddd", dec14()).unwrap(),
            "Woche Monday"
        );
    }

    #[test]
    fn bracket_literal_with_zero_padded_date() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        assert_eq!(
            format_moment("YYYY/[Daily]/MM/YYYY-MM-DD", d).unwrap(),
            "2026/Daily/01/2026-01-05"
        );
    }

    #[test]
    fn literals_are_unicode_safe() {
        assert_eq!(
            format_moment("[Tägliche Notiz 📓] YYYY", dec14()).unwrap(),
            "Tägliche Notiz 📓 2026"
        );
        assert_eq!(format_moment(r"\ä\📓YYYY", dec14()).unwrap(), "ä📓2026");
        // An unterminated bracket before multi-byte text keeps it intact.
        assert_eq!(format_moment("YY/[Ünï", dec14()).unwrap(), "26/Ünï");
    }
}
