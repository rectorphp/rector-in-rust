use mago_syntax::cst::Program;

use crate::edit::Edit;
use crate::rule::{Context, Rule};
use crate::rules::method_void::{Visibility, add_void_return_types};

/// Adds `: void` to a private method that never returns a value. Private means
/// every caller is in sight, so the type is a fact, not a guess.
/// Port of reco's add-private-method-void-return-type.
pub struct AddPrivateMethodVoidReturnType;

impl Rule for AddPrivateMethodVoidReturnType {
    fn name(&self) -> &'static str {
        "add-private-method-void-return-type"
    }

    fn apply(&self, program: &Program<'_>, context: &Context<'_>) -> Vec<Edit> {
        add_void_return_types(program, context, Visibility::Private)
    }
}
