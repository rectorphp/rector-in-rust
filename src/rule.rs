use mago_syntax::cst::Program;

use crate::edit::Edit;
use crate::php_version::PhpVersion;
use crate::project::Project;

/// What a rule sees besides the tree: the file source, facts collected across
/// the whole project, and the target PHP version.
pub struct Context<'a> {
    pub source: &'a str,
    pub project: &'a Project,
    pub php_version: Option<PhpVersion>,
}

impl Context<'_> {
    /// True unless a known project version is lower than the one asked for.
    pub fn supports(&self, required: PhpVersion) -> bool {
        self.php_version.is_none_or(|version| version >= required)
    }
}

pub trait Rule: Sync + Send {
    fn name(&self) -> &'static str;

    fn apply(&self, program: &Program<'_>, context: &Context<'_>) -> Vec<Edit>;
}
