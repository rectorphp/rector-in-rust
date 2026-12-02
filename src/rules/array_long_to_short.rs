use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_program_mut};

use crate::edit::Edit;
use crate::rule::{Context, Rule};

/// `array(1, 2)` => `[1, 2]`. Port of reco's array-long-to-short.
pub struct ArrayLongToShort;

impl Rule for ArrayLongToShort {
    fn name(&self) -> &'static str {
        "array-long-to-short"
    }

    fn apply(&self, program: &Program<'_>, _context: &Context<'_>) -> Vec<Edit> {
        let mut visitor = Visitor { edits: Vec::new() };
        walk_program_mut(&mut visitor, program, &mut ());
        visitor.edits
    }
}

struct Visitor {
    edits: Vec<Edit>,
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Visitor {
    fn walk_in_legacy_array(&mut self, array: &'ast LegacyArray<'arena>, _: &mut ()) {
        // Like Rector, blank the keyword and keep anything between it and `(`.
        let keyword = array.array.span;
        self.edits.push(Edit::replace(
            keyword.start.offset as usize,
            keyword.end.offset as usize,
            "",
        ));

        let left = array.left_parenthesis;
        self.edits
            .push(Edit::replace(left.start.offset as usize, left.end.offset as usize, "["));

        let right = array.right_parenthesis;
        self.edits.push(Edit::replace(
            right.start.offset as usize,
            right.end.offset as usize,
            "]",
        ));
    }
}
