use mago_span::HasSpan;

/// Text of a node in the source.
pub fn text<'a>(source: &'a str, node: &impl HasSpan) -> &'a str {
    let span = node.span();
    &source[span.start.offset as usize..span.end.offset as usize]
}

/// The `/** ... */` docblock right before the offset, when only whitespace
/// separates them.
pub fn docblock_before(source: &str, offset: usize) -> Option<&str> {
    let before = source[..offset].trim_end();
    if !before.ends_with("*/") {
        return None;
    }
    let start = before.rfind("/**")?;
    Some(&before[start..])
}

pub fn short_name(name: &[u8]) -> String {
    let name = String::from_utf8_lossy(name);
    name.rsplit('\\').next().unwrap_or_default().to_ascii_lowercase()
}
