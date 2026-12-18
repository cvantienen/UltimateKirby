use std::ffi::CString;

/// Punctuation supported by the pinned native menu font.
pub(super) fn portable(character: char) -> char {
    match character {
        '·' | '•' | '–' | '—' => '-',
        '→' | '›' => '>',
        '←' | '‹' => '<',
        _ => character,
    }
}

/// Semantic fragments are built with the snapshot, never in the draw callback.
pub(crate) struct Detail {
    pub(crate) label: Option<CString>,
    pub(crate) value: CString,
    pub(crate) control: bool,
}

fn owned(value: &str) -> CString {
    CString::new(value.chars().map(portable).collect::<String>()).unwrap_or_default()
}

fn chrome(value: &str) -> String {
    value
        .replace(" / ", " · ")
        .replace("Up/Down", "Up · Down")
        .replace("Left/Right", "Left · Right")
        .replace("ZL/ZR", "ZL · ZR")
        .replace("R3/L3", "R3 · L3")
        .replace("B/R3", "B · R3")
        .replace("B/L3", "B · L3")
        .replace("A/R3", "A · R3")
        .replace("A/Left", "A · Left")
        .replace("ON/OFF", "On or off")
        .replace("show/hide", "show or hide")
        .replace("record/pause", "record or pause")
        .replace("actions/timings", "actions and timings")
        .replace("Conditional/spatial", "Conditional · spatial")
        .replace("Roll/spot/air", "Roll, spot dodge, air")
        .replace("grabs/backup", "grabs and backup")
        .replace("Left · Right/A", "Left · Right · A")
        .replace("A / ZL+ZR", "A or ZL+ZR")
        .replace(
            "add / rename / duplicate / delete",
            "add, rename, duplicate, delete",
        )
        .replace("startup/recovery", "startup and recovery")
        .replace("select/change", "select and change")
        .replace("save/discard", "save or discard")
        .replace("older/newer", "older · newer")
        .replace("alphabet / term picker", "alphabet or term picker")
}

fn control_key(value: &str) -> bool {
    let key = value
        .trim()
        .trim_start_matches("Hold ")
        .trim_start_matches("hold ");
    [
        "L",
        "R",
        "A",
        "B",
        "X",
        "Y",
        "ZL",
        "ZR",
        "R3",
        "L3",
        "Up",
        "Down",
        "Left",
        "Right",
        "Minus",
        "Release L",
    ]
    .iter()
    .any(|prefix| {
        key == *prefix
            || key.starts_with(&format!("{prefix} "))
            || key.starts_with(&format!("{prefix}+"))
            || key.starts_with(&format!("{prefix}/"))
    })
}

/// `chrome_line` is false for library names and other source-owned strings.
/// In particular, slashes in file paths and recipe names are never rewritten.
pub(super) fn details(value: &str, chrome_line: bool) -> Vec<Detail> {
    if !chrome_line {
        return vec![Detail {
            label: None,
            value: CString::new(value).unwrap_or_default(),
            control: false,
        }];
    }
    let value = field_source(value);
    value
        .split(" | ")
        .map(|part| {
            let (label, text, control) = match part.split_once(": ") {
                Some((label, text)) if !label.contains("/") || control_key(label) => {
                    (Some(owned(&chrome(label))), text, control_key(label))
                }
                Some(_) => (None, part, false),
                None => (None, part, false),
            };
            let label = label.map(|label| {
                if control {
                    let text = label.to_str().unwrap_or_default();
                    let key = text.trim_start_matches("Hold ").trim_start_matches("hold ");
                    let key = if key.starts_with("L +")
                        || key.starts_with("L+")
                        || key == "Minus"
                        || key.starts_with("Release")
                    {
                        key.to_owned()
                    } else {
                        format!("L + {key}")
                    };
                    owned(&format!("[{key}]"))
                } else {
                    label
                }
            });
            Detail {
                label,
                value: owned(&chrome(text)),
                control,
            }
        })
        .collect()
}

/// Remove only the editor's focus decoration, never punctuation inside values.
pub(super) fn field_source(value: &str) -> &str {
    let value = value.trim();
    match value.strip_prefix('>') {
        Some(value) => {
            let value = value.trim_start();
            value
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']'))
                .unwrap_or(value)
        }
        None => value,
    }
}

pub(super) fn is_control_line(value: &str) -> bool {
    value.split(" | ").any(|part| {
        part.split_once(':')
            .is_some_and(|(key, _)| control_key(key))
    }) || value.starts_with("Visible menu:")
}

pub(super) mod text_cache {
    //! Explicit owned C-string copies for cached UI. Never reuse a Vec<String>
    //! allocation as Vec<CString> or transfer the source strings' byte allocations.
    use std::ffi::CString;

    /// Copies valid UTF-8 bytes into an independently owned NUL-terminated CString.
    pub(crate) fn copy_text(text: &str) -> Result<Option<CString>, &'static str> {
        if text.as_bytes().contains(&0) {
            return Ok(None);
        }
        let size = text.len().checked_add(1).ok_or("Menu text is too large")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .map_err(|_| "Not enough memory for menu text")?;
        // The Switch host font may lack punctuation glyphs; keep cached UI text portable.
        for character in text.chars() {
            let mut encoded = [0; 4];
            bytes.extend_from_slice(
                super::portable(character)
                    .encode_utf8(&mut encoded)
                    .as_bytes(),
            );
        }
        bytes.push(0);
        // Safe constructor, including empty strings: every retained entry owns at
        // least the NUL byte. Exact capacity avoids a shrink/reallocation step.
        CString::from_vec_with_nul(bytes)
            .map(Some)
            .map_err(|_| "Invalid menu text")
    }
    /// Reserves and copies each display line into separately owned C strings.
    pub(crate) fn copy_lines(lines: &[String]) -> Result<Vec<CString>, &'static str> {
        let mut cached = Vec::new();
        cached
            .try_reserve_exact(lines.len())
            .map_err(|_| "Not enough memory for menu rows")?;
        for source in lines {
            cached.push(
                copy_text(source)?
                    .unwrap_or_else(|| c"Invalid menu text (embedded NUL)".to_owned()),
            );
        }
        Ok(cached)
    }

    #[cfg(test)]
    owned_menu_tests! { view;
        /// Ownership and text-validity regressions for native display copies.
        mod tests {
            include!("../../../tests/unit/live/settings_menu/view/text_cache_tests.rs");
        }
    }
}
