use mago_span::HasSpan;
use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_block_mut, walk_program_mut};

use crate::edit::Edit;
use crate::php_version::PhpVersion;
use crate::rule::{Context, Rule};
use crate::source::docblock_before;

const FORBIDDEN_METHODS: [&str; 3] = ["__construct", "__destruct", "__clone"];

/// Adds `: void` to a private method that never returns a value. Private means
/// every caller is in sight, so the type is a fact, not a guess.
/// Port of reco's add-private-method-void-return-type.
pub struct AddPrivateMethodVoidReturnType;

impl Rule for AddPrivateMethodVoidReturnType {
    fn name(&self) -> &'static str {
        "add-private-method-void-return-type"
    }

    fn apply(&self, program: &Program<'_>, context: &Context<'_>) -> Vec<Edit> {
        if !context.supports(PhpVersion::new(7, 1)) {
            return Vec::new();
        }
        let mut visitor = Visitor {
            source: context.source,
            edits: Vec::new(),
        };
        walk_program_mut(&mut visitor, program, &mut ());
        visitor.edits
    }
}

struct Visitor<'s> {
    source: &'s str,
    edits: Vec<Edit>,
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Visitor<'_> {
    fn walk_in_method(&mut self, method: &'ast Method<'arena>, _: &mut ()) {
        if method.return_type_hint.is_some() {
            return;
        }
        let MethodBody::Concrete(body) = &method.body else {
            return;
        };
        if !method
            .modifiers
            .nodes
            .iter()
            .any(|modifier| matches!(modifier, Modifier::Private(_)))
        {
            return;
        }

        let name = String::from_utf8_lossy(method.name.value).to_ascii_lowercase();
        if FORBIDDEN_METHODS.contains(&name.as_str()) {
            return;
        }

        let docblock = docblock_before(self.source, method.span().start.offset as usize);
        if docblock.is_some_and(|docblock| docblock.contains("@return")) {
            return;
        }

        let mut exits = Exits::default();
        walk_block_mut(&mut exits, body, &mut ());
        if exits.returns_value || exits.yields {
            return;
        }

        // A method that always throws is `never`, not `void`.
        if !exits.returns_bare && never_completes(body.statements.nodes) {
            return;
        }

        let offset = method.parameter_list.right_parenthesis.end.offset as usize;
        self.edits.push(Edit::insert(offset, ": void"));
    }
}

/// How a function body leaves, ignoring nested functions and classes.
#[derive(Default)]
struct Exits {
    returns_value: bool,
    returns_bare: bool,
    yields: bool,
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Exits {
    fn walk_closure(&mut self, _: &'ast Closure<'arena>, _: &mut ()) {}
    fn walk_arrow_function(&mut self, _: &'ast ArrowFunction<'arena>, _: &mut ()) {}
    fn walk_function(&mut self, _: &'ast Function<'arena>, _: &mut ()) {}
    fn walk_class(&mut self, _: &'ast Class<'arena>, _: &mut ()) {}
    fn walk_anonymous_class(&mut self, _: &'ast AnonymousClass<'arena>, _: &mut ()) {}

    fn walk_in_return(&mut self, r#return: &'ast Return<'arena>, _: &mut ()) {
        if r#return.value.is_some() {
            self.returns_value = true;
        } else {
            self.returns_bare = true;
        }
    }

    fn walk_in_yield(&mut self, _: &'ast Yield<'arena>, _: &mut ()) {
        self.yields = true;
    }
}

fn never_completes(statements: &[Statement<'_>]) -> bool {
    statements.iter().any(statement_never_completes)
}

fn statement_never_completes(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::Expression(expression) => matches!(expression.expression, Expression::Throw(_)),
        Statement::Block(block) => never_completes(block.statements.nodes),
        Statement::If(r#if) => match &r#if.body {
            IfBody::Statement(body) => {
                let Some(else_clause) = &body.else_clause else {
                    return false;
                };
                statement_never_completes(body.statement)
                    && body
                        .else_if_clauses
                        .nodes
                        .iter()
                        .all(|clause| statement_never_completes(clause.statement))
                    && statement_never_completes(else_clause.statement)
            }
            IfBody::ColonDelimited(_) => false,
        },
        _ => false,
    }
}
