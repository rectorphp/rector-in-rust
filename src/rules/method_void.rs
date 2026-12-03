use mago_span::HasSpan;
use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_program_mut};

use crate::analysis::{Exits, never_returns};
use crate::edit::Edit;
use crate::php_version::PhpVersion;
use crate::rule::Context;
use crate::source::{docblock_before, short_name};

const FORBIDDEN_METHODS: [&str; 3] = ["__construct", "__destruct", "__clone"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Protected,
    Public,
}

/// Adds `: void` to the methods of one visibility that never return a value.
/// Shared by the private, protected and public void rules.
pub fn add_void_return_types(program: &Program<'_>, context: &Context<'_>, visibility: Visibility) -> Vec<Edit> {
    if !context.supports(PhpVersion::new(7, 1)) {
        return Vec::new();
    }
    let mut visitor = Visitor {
        context,
        visibility,
        edits: Vec::new(),
    };
    walk_program_mut(&mut visitor, program, &mut ());
    visitor.edits
}

#[derive(PartialEq, Eq)]
enum Kind {
    Class,
    Trait,
    Enum,
    AnonymousClass,
}

/// The class-like a method lives in.
struct Scope<'a> {
    kind: Kind,
    name: String,
    parent: Option<String>,
    is_final: bool,
    members: &'a [ClassLikeMember<'a>],
}

impl Scope<'_> {
    fn uses_trait(&self) -> bool {
        self.members
            .iter()
            .any(|member| matches!(member, ClassLikeMember::TraitUse(_)))
    }
}

struct Visitor<'c> {
    context: &'c Context<'c>,
    visibility: Visibility,
    edits: Vec<Edit>,
}

impl Visitor<'_> {
    fn visit_members(&mut self, scope: &Scope<'_>) {
        for member in scope.members {
            if let ClassLikeMember::Method(method) = member
                && self.should_add_void(method, scope)
            {
                let offset = method.parameter_list.right_parenthesis.end.offset as usize;
                self.edits.push(Edit::insert(offset, ": void"));
            }
        }
    }

    fn should_add_void(&self, method: &Method<'_>, scope: &Scope<'_>) -> bool {
        if method.return_type_hint.is_some() || visibility(method) != self.visibility {
            return false;
        }
        let MethodBody::Concrete(body) = &method.body else {
            return false;
        };
        if has_modifier(method, |modifier| matches!(modifier, Modifier::Abstract(_))) {
            return false;
        }

        let name = String::from_utf8_lossy(method.name.value).to_ascii_lowercase();
        if FORBIDDEN_METHODS.contains(&name.as_str()) {
            return false;
        }
        // Symfony's Command::execute() must return an exit code.
        if scope.parent.as_deref() == Some("command") && name == "execute" {
            return false;
        }

        let docblock = docblock_before(self.context.source, method.span().start.offset as usize);
        if docblock.is_some_and(|docblock| docblock.contains("@return")) {
            return false;
        }

        if Exits::of(body).returns_value_or_yields() {
            return false;
        }

        let sealed = scope.is_final
            || matches!(scope.kind, Kind::Enum | Kind::AnonymousClass)
            || has_modifier(method, |modifier| matches!(modifier, Modifier::Final(_)));

        // A method that always throws is `never`; a child may still override it
        // with one that returns, so only a sealed one is safe to make `void`.
        if never_returns(body) && (self.visibility == Visibility::Private || !sealed) {
            return false;
        }

        if self.visibility == Visibility::Private {
            return true;
        }

        // A trait method runs in classes out of sight, and a used trait may
        // declare the same method.
        if scope.kind == Kind::Trait || scope.uses_trait() {
            return false;
        }

        // An empty overridable method is a hook for children to fill in.
        if !sealed && body.statements.nodes.is_empty() && !is_test_method(scope, &name) {
            return false;
        }

        if scope.kind == Kind::Class {
            return self.context.project.descendant_returns_value(&scope.name, &name) == Some(false);
        }
        true
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Visitor<'_> {
    fn walk_in_class(&mut self, class: &'ast Class<'arena>, _: &mut ()) {
        self.visit_members(&Scope {
            kind: Kind::Class,
            name: short_name(class.name.value),
            parent: class
                .extends
                .as_ref()
                .and_then(|extends| extends.types.nodes.first())
                .map(|parent| short_name(parent.last_segment())),
            is_final: class
                .modifiers
                .nodes
                .iter()
                .any(|modifier| matches!(modifier, Modifier::Final(_))),
            members: class.members.nodes,
        });
    }

    fn walk_in_trait(&mut self, r#trait: &'ast Trait<'arena>, _: &mut ()) {
        self.visit_members(&Scope {
            kind: Kind::Trait,
            name: short_name(r#trait.name.value),
            parent: None,
            is_final: false,
            members: r#trait.members.nodes,
        });
    }

    fn walk_in_enum(&mut self, r#enum: &'ast Enum<'arena>, _: &mut ()) {
        self.visit_members(&Scope {
            kind: Kind::Enum,
            name: short_name(r#enum.name.value),
            parent: None,
            is_final: true,
            members: r#enum.members.nodes,
        });
    }

    fn walk_in_anonymous_class(&mut self, class: &'ast AnonymousClass<'arena>, _: &mut ()) {
        self.visit_members(&Scope {
            kind: Kind::AnonymousClass,
            name: String::new(),
            parent: None,
            is_final: true,
            members: class.members.nodes,
        });
    }
}

fn visibility(method: &Method<'_>) -> Visibility {
    if has_modifier(method, |modifier| matches!(modifier, Modifier::Private(_))) {
        Visibility::Private
    } else if has_modifier(method, |modifier| matches!(modifier, Modifier::Protected(_))) {
        Visibility::Protected
    } else {
        Visibility::Public
    }
}

fn has_modifier(method: &Method<'_>, predicate: impl Fn(&Modifier<'_>) -> bool) -> bool {
    method.modifiers.nodes.iter().any(predicate)
}

/// A PHPUnit test method is called by the runner, never overridden as a hook.
fn is_test_method(scope: &Scope<'_>, name: &str) -> bool {
    scope
        .parent
        .as_deref()
        .is_some_and(|parent| parent.ends_with("testcase"))
        && name.starts_with("test")
}
