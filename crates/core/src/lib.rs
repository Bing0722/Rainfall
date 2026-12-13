//! Pure value types and Windows naming rules.

use percent_encoding::percent_decode_str;

fn prefix(value: &str, units: usize) -> &str {
    let mut left = units;
    for (index, c) in value.char_indices() {
        if c.len_utf16() > left {
            return &value[..index];
        }
        left -= c.len_utf16();
    }
    value
}

/// Return a Windows leaf only. Numbering and extension share the same UTF-16 budget.
pub fn download_name(
    user: &str,
    disposition: &str,
    tail: &str,
    fallback: &str,
    index: u32,
) -> String {
    let mut regular = None;
    let mut extended = None;
    for part in disposition.split(';').skip(1) {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        if key.trim().eq_ignore_ascii_case("filename*") {
            let mut parts = value.splitn(3, '\'');
            if parts
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case("utf-8"))
            {
                extended = parts
                    .nth(1)
                    .and_then(|s| percent_decode_str(s).decode_utf8().ok());
            }
        } else if key.trim().eq_ignore_ascii_case("filename") {
            regular = Some(value);
        }
    }
    let decoded = percent_decode_str(tail).decode_utf8_lossy();
    let raw = [Some(user), extended.as_deref(), regular, Some(&decoded)]
        .into_iter()
        .flatten()
        .find(|s| !s.trim().is_empty())
        .unwrap_or(fallback);
    let name: String = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut name = name
        .trim_start_matches(' ')
        .trim_end_matches([' ', '.'])
        .to_owned();
    if name.is_empty() {
        name = fallback.to_owned()
    }
    let device = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        device.as_str(),
        "CON" | "AUX" | "NUL" | "PRN" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        device
            .strip_prefix(p)
            .is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n))
    }) {
        name.insert(0, '_');
    }
    let suffix = if index == 0 {
        String::new()
    } else {
        format!(" ({index})")
    };
    let budget = 180 - suffix.len();
    let (stem, ext) = name
        .rfind('.')
        .filter(|&i| i > 0)
        .map(|i| name.split_at(i))
        .unwrap_or((&name, ""));
    let ext = prefix(ext, budget - 2).trim_end_matches([' ', '.']);
    let stem = prefix(stem, budget - ext.encode_utf16().count()).trim_end_matches([' ', '.']);
    format!("{}{suffix}{ext}", if stem.is_empty() { "_" } else { stem })
}

#[test]
fn windows_leaf_and_numbering() {
    let name =
        |user: &str, header: &str, n| download_name(user, header, "a%20b.bin", "fallback", n);
    assert_eq!(name("", "", 0), "a b.bin");
    assert_eq!(
        name(
            "",
            "attachment; filename=a; filename*=UTF-8''%E9%9B%A8.txt",
            1
        ),
        "雨 (1).txt"
    );
    assert_eq!(name(r"..\ CON.txt. ", "", 0), "_CON.txt");
    assert_eq!(name("..", "", 0), "fallback");
    assert_eq!(name(" a:b?. ", "", 0), "a_b_");
    let long = name(&format!("{}.zip", "🌧".repeat(100)), "", 7);
    assert!(long.ends_with(" (7).zip") && long.encode_utf16().count() <= 180);
}
