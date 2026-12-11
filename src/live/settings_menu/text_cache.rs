//! Explicit owned C-string copies for cached UI. Never reuse a Vec<String>
//! allocation as Vec<CString> or transfer the source strings' byte allocations.
//! Technical: Copies display strings into separately owned, valid native C strings.
//! Plain English: Makes safe text copies for the menu renderer.
use std::ffi::CString;

/// Copies valid UTF-8 bytes into an independently owned NUL-terminated CString.
pub(super) fn copy_text(text: &str) -> Result<Option<CString>, &'static str> {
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
            super::presentation_cache::portable(character)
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
pub(super) fn copy_lines(lines: &[String]) -> Result<Vec<CString>, &'static str> {
    let mut cached = Vec::new();
    cached
        .try_reserve_exact(lines.len())
        .map_err(|_| "Not enough memory for menu rows")?;
    for source in lines {
        cached.push(
            copy_text(source)?.unwrap_or_else(|| c"Invalid menu text (embedded NUL)".to_owned()),
        );
    }
    Ok(cached)
}

#[cfg(test)]
owned_menu_tests! { view;
    /// Ownership and text-validity regressions for native display copies.
    #[path = "../../../tests/unit/live/settings_menu/view/text_cache_tests.rs"]
    mod tests;
}
