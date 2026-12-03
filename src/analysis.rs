use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_block_mut};

/// How a function body leaves, ignoring nested functions and classes.
#[derive(Default)]
pub struct Exits {
    pub returns_value: bool,
    pub returns_bare: bool,
    pub yields: bool,
}

impl Exits {
    pub fn of(body: &Block<'_>) -> Self {
        let mut exits = Self::default();
        walk_block_mut(&mut exits, body, &mut ());
        exits
    }

    pub fn returns_value_or_yields(&self) -> bool {
        self.returns_value || self.yields
    }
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

/// True when the body always throws, so it is `never` rather than `void`.
pub fn never_returns(body: &Block<'_>) -> bool {
    !Exits::of(body).returns_bare && never_completes(body.statements.nodes)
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
