use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhpVersion {
    pub major: u32,
    pub minor: u32,
}

impl PhpVersion {
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    /// Parses `8.1`, `^7.4`, `>=8.0 <8.4`, `~8.2.0`: the first version in the
    /// constraint is the lowest one the project supports.
    pub fn parse(constraint: &str) -> Option<Self> {
        let start = constraint.find(|character: char| character.is_ascii_digit())?;
        let mut parts = constraint[start..]
            .split(|character: char| !character.is_ascii_digit() && character != '.')
            .next()?
            .split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().and_then(|minor| minor.parse().ok()).unwrap_or(0);
        Some(Self { major, minor })
    }

    /// Reads `require.php`, falling back to `config.platform.php`.
    pub fn from_composer_json(path: &Path) -> Option<Self> {
        let contents = std::fs::read_to_string(path).ok()?;
        let json: serde_json::Value = serde_json::from_str(&contents).ok()?;
        json.pointer("/require/php")
            .or_else(|| json.pointer("/config/platform/php"))
            .and_then(|value| value.as_str())
            .and_then(Self::parse)
    }
}

impl std::fmt::Display for PhpVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}", self.major, self.minor)
    }
}
