use std::path::Path;

use aix_core::primitive::{PatchEdit, PrimitiveError};

pub const MAX_EDIT_BYTES: usize = 4 * 1024 * 1024;

pub async fn read_text(path: &Path) -> Result<String, PrimitiveError> {
    let bytes = tokio::fs::read(path).await?;
    if bytes.len() > MAX_EDIT_BYTES {
        return Err(PrimitiveError::Failed(format!(
            "file is too large to edit (limit {} bytes)",
            MAX_EDIT_BYTES
        )));
    }
    String::from_utf8(bytes)
        .map_err(|_| PrimitiveError::Failed("edit requires a UTF-8 text file".to_string()))
}

pub fn apply_edits(content: &str, edits: &[PatchEdit]) -> Result<String, PrimitiveError> {
    let mut updated = content.to_string();
    for edit in edits {
        if edit.old.is_empty() || !updated.contains(&edit.old) {
            return Err(PrimitiveError::Failed(format!(
                "old text not found: {}",
                preview(&edit.old)
            )));
        }
        updated = updated.replacen(&edit.old, &edit.new, 1);
    }
    Ok(updated)
}

fn preview(text: &str) -> String {
    text.replace(['\n', '\r'], " ").chars().take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(old: &str, new: &str) -> PatchEdit {
        PatchEdit {
            old: old.to_string(),
            new: new.to_string(),
        }
    }

    #[test]
    fn replaces_the_first_occurrence_of_each_edit_in_order() {
        let updated = apply_edits("one two one", &[edit("one", "1"), edit("two", "2")]).unwrap();
        assert_eq!(updated, "1 2 one");
    }

    #[test]
    fn fails_when_old_text_is_missing() {
        let result = apply_edits("original", &[edit("missing", "x")]);
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }

    #[test]
    fn rejects_empty_old_text() {
        let result = apply_edits("original", &[edit("", "x")]);
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }
}
