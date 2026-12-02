use mago_span::HasSpan;
use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_program_mut};

use crate::edit::Edit;
use crate::rule::{Context, Rule};
use crate::source::{docblock_before, short_name, text};

const DOCTRINE_MARKERS: [&str; 3] = ["Entity", "Embeddable", "MappedSuperclass"];

/// Marks a class `final` when nothing in the project extends or mocks it.
/// Port of reco's finalize-classes-without-children.
pub struct FinalizeClassesWithoutChildren;

impl Rule for FinalizeClassesWithoutChildren {
    fn name(&self) -> &'static str {
        "finalize-classes-without-children"
    }

    fn apply(&self, program: &Program<'_>, context: &Context<'_>) -> Vec<Edit> {
        let mut visitor = Visitor {
            context,
            edits: Vec::new(),
        };
        walk_program_mut(&mut visitor, program, &mut ());
        visitor.edits
    }
}

struct Visitor<'c> {
    context: &'c Context<'c>,
    edits: Vec<Edit>,
}

impl Visitor<'_> {
    fn is_doctrine_mapped(&self, class: &Class<'_>) -> bool {
        let source = self.context.source;
        let attributes = class.attribute_lists.nodes.iter().map(|list| text(source, list));
        let docblock = docblock_before(source, class.span().start.offset as usize);

        attributes
            .chain(docblock)
            .any(|annotation| DOCTRINE_MARKERS.iter().any(|marker| annotation.contains(marker)))
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Visitor<'_> {
    fn walk_in_class(&mut self, class: &'ast Class<'arena>, _: &mut ()) {
        let has_blocking_modifier = class
            .modifiers
            .nodes
            .iter()
            .any(|modifier| matches!(modifier, Modifier::Abstract(_) | Modifier::Final(_)));
        if has_blocking_modifier {
            return;
        }

        let name = short_name(class.name.value);
        let project = self.context.project;
        if project.extended_classes.contains(&name) || project.mocked_classes.contains(&name) {
            return;
        }

        if self.is_doctrine_mapped(class) {
            return;
        }

        // Before `readonly` when present, so the indentation stays in front.
        let first_keyword = class
            .modifiers
            .nodes
            .first()
            .map_or(class.class.span, |modifier| modifier.get_keyword().span);
        self.edits
            .push(Edit::insert(first_keyword.start.offset as usize, "final "));
    }
}
