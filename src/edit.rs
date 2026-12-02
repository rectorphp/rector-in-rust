/// A byte-range replacement in the original source. Rules emit edits instead of
/// reprinting the tree, so every untouched byte - whitespace, comments - survives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl Edit {
    pub fn insert(offset: usize, text: impl Into<String>) -> Self {
        Self {
            start: offset,
            end: offset,
            text: text.into(),
        }
    }

    pub fn replace(start: usize, end: usize, text: impl Into<String>) -> Self {
        Self {
            start,
            end,
            text: text.into(),
        }
    }
}

/// Applies edits to the source. An edit overlapping an earlier one is dropped,
/// so two rules can never corrupt the same bytes.
pub fn apply_edits(source: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|edit| (edit.start, edit.end));

    let mut result = String::with_capacity(source.len());
    let mut cursor = 0;
    for edit in edits {
        if edit.start < cursor {
            continue;
        }
        result.push_str(&source[cursor..edit.start]);
        result.push_str(&edit.text);
        cursor = edit.end;
    }
    result.push_str(&source[cursor..]);
    result
}
