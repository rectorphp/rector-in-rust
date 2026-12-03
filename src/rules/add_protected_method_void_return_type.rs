use mago_syntax::cst::Program;

use crate::edit::Edit;
use crate::rule::{Context, Rule};
use crate::rules::method_void::{Visibility, add_void_return_types};

/// Adds `: void` to a protected method that never returns a value, unless a
/// subclass overrides it with one that does or it is an empty hook.
/// Port of reco's add-protected-method-void-return-type.
pub struct AddProtectedMethodVoidReturnType;

impl Rule for AddProtectedMethodVoidReturnType {
    fn name(&self) -> &'static str {
        "add-protected-method-void-return-type"
    }

    fn apply(&self, program: &Program<'_>, context: &Context<'_>) -> Vec<Edit> {
        add_void_return_types(program, context, Visibility::Protected)
    }
}
