pub mod add_private_method_void_return_type;
pub mod add_protected_method_void_return_type;
pub mod add_public_method_void_return_type;
pub mod array_long_to_short;
pub mod finalize_classes_without_children;
mod method_void;

use crate::rule::Rule;

/// Every registered rule, in the order they run.
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(array_long_to_short::ArrayLongToShort),
        Box::new(finalize_classes_without_children::FinalizeClassesWithoutChildren),
        Box::new(add_private_method_void_return_type::AddPrivateMethodVoidReturnType),
        Box::new(add_protected_method_void_return_type::AddProtectedMethodVoidReturnType),
        Box::new(add_public_method_void_return_type::AddPublicMethodVoidReturnType),
    ]
}
