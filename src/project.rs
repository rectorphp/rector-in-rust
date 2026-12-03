use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use mago_syntax::cst::*;
use mago_syntax::walker::{MutWalker, walk_program_mut};

use crate::analysis::Exits;
use crate::source::short_name;

const MOCK_METHODS: [&str; 6] = [
    "createmock",
    "createpartialmock",
    "createstub",
    "getmockbuilder",
    "createconfiguredmock",
    "mock",
];

/// Facts no single file can tell: which classes something extends or mocks,
/// and how the class tree looks. Names are compared by lowercase short name,
/// so a clash between namespaces only ever makes a rule skip more, never
/// change more.
#[derive(Debug, Default)]
pub struct Project {
    pub extended_classes: HashSet<String>,
    pub mocked_classes: HashSet<String>,
    pub classes: Vec<ClassInfo>,
    index: OnceLock<ClassIndex>,
}

#[derive(Debug)]
pub struct ClassInfo {
    pub name: String,
    pub parent: Option<String>,
    /// Lowercase names of the methods that return a value or yield.
    pub value_returning_methods: HashSet<String>,
}

#[derive(Debug, Default)]
struct ClassIndex {
    declaration_counts: HashMap<String, usize>,
    children: HashMap<String, Vec<usize>>,
}

impl Project {
    pub fn collect(&mut self, program: &Program<'_>) {
        let mut collector = Collector { project: self };
        walk_program_mut(&mut collector, program, &mut ());
    }

    pub fn merge(mut self, other: Project) -> Self {
        self.extended_classes.extend(other.extended_classes);
        self.mocked_classes.extend(other.mocked_classes);
        self.classes.extend(other.classes);
        self
    }

    /// Whether a subclass of the class overrides the method with one returning
    /// a value. None when the class name is declared more than once, so its
    /// subclasses cannot be told apart.
    pub fn descendant_returns_value(&self, class: &str, method: &str) -> Option<bool> {
        let index = self.index.get_or_init(|| self.build_index());
        if index.declaration_counts.get(class) != Some(&1) {
            return None;
        }

        let mut visited = HashSet::new();
        let mut pending = vec![class.to_string()];
        while let Some(current) = pending.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            for &child in index.children.get(&current).into_iter().flatten() {
                let child = &self.classes[child];
                if child.value_returning_methods.contains(method) {
                    return Some(true);
                }
                pending.push(child.name.clone());
            }
        }
        Some(false)
    }

    fn build_index(&self) -> ClassIndex {
        let mut index = ClassIndex::default();
        for (position, class) in self.classes.iter().enumerate() {
            *index.declaration_counts.entry(class.name.clone()).or_default() += 1;
            if let Some(parent) = &class.parent {
                index.children.entry(parent.clone()).or_default().push(position);
            }
        }
        index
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

        let value_returning_methods = class
            .members
            .nodes
            .iter()
            .filter_map(|member| match member {
                ClassLikeMember::Method(method) => Some(method),
                _ => None,
            })
            .filter(|method| match &method.body {
                MethodBody::Concrete(body) => Exits::of(body).returns_value_or_yields(),
                MethodBody::Abstract(_) => false,
            })
            .map(|method| String::from_utf8_lossy(method.name.value).to_ascii_lowercase())
            .collect();

        self.project.classes.push(ClassInfo {
            name: short_name(class.name.value),
            parent: class
                .extends
                .as_ref()
                .and_then(|extends| extends.types.nodes.first())
                .map(|parent| short_name(parent.value())),
            value_returning_methods,
        });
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
