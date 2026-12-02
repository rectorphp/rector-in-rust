use std::collections::HashSet;

use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_program_mut};

use crate::source::short_name;

const MOCK_METHODS: [&str; 6] = [
    "createmock",
    "createpartialmock",
    "createstub",
    "getmockbuilder",
    "createconfiguredmock",
    "mock",
];

/// Facts no single file can tell: which classes something extends or mocks.
/// Names are compared by lowercase short name, so a clash between namespaces
/// only ever makes a rule skip more, never change more.
#[derive(Debug, Default)]
pub struct Project {
    pub extended_classes: HashSet<String>,
    pub mocked_classes: HashSet<String>,
}

impl Project {
    pub fn collect(&mut self, program: &Program<'_>) {
        let mut collector = Collector { project: self };
        walk_program_mut(&mut collector, program, &mut ());
    }

    pub fn merge(mut self, other: Project) -> Self {
        self.extended_classes.extend(other.extended_classes);
        self.mocked_classes.extend(other.mocked_classes);
        self
    }
}

struct Collector<'p> {
    project: &'p mut Project,
}

impl Collector<'_> {
    fn collect_extends(&mut self, extends: &Option<Extends<'_>>) {
        for identifier in extends.iter().flat_map(|extends| extends.types.nodes) {
            self.project.extended_classes.insert(short_name(identifier.value()));
        }
    }

    fn collect_mock(&mut self, method: &ClassLikeMemberSelector<'_>, argument_list: &ArgumentList<'_>) {
        let ClassLikeMemberSelector::Identifier(method_name) = method else {
            return;
        };
        if !MOCK_METHODS.contains(&String::from_utf8_lossy(method_name.value).to_ascii_lowercase().as_str()) {
            return;
        }
        let Some(Argument::Positional(argument)) = argument_list.arguments.nodes.first() else {
            return;
        };
        if let Expression::Access(Access::ClassConstant(access)) = argument.value
            && let Expression::Identifier(class) = access.class
            && let ClassLikeConstantSelector::Identifier(constant) = &access.constant
            && constant.value.eq_ignore_ascii_case(b"class")
        {
            self.project.mocked_classes.insert(short_name(class.value()));
        }
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Collector<'_> {
    fn walk_in_class(&mut self, class: &'ast Class<'arena>, _: &mut ()) {
        self.collect_extends(&class.extends);
    }

    fn walk_in_anonymous_class(&mut self, class: &'ast AnonymousClass<'arena>, _: &mut ()) {
        self.collect_extends(&class.extends);
    }

    fn walk_in_method_call(&mut self, call: &'ast MethodCall<'arena>, _: &mut ()) {
        self.collect_mock(&call.method, &call.argument_list);
    }

    fn walk_in_static_method_call(&mut self, call: &'ast StaticMethodCall<'arena>, _: &mut ()) {
        self.collect_mock(&call.method, &call.argument_list);
    }
}
