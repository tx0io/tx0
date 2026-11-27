//! The rules of the C pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;
use tx0_syntax::SyntaxNode;

use crate::scope::{Scopes, Target};
use crate::syntax::{has_directive, in_macro_use, recovered};

mod assignment_in_condition;
mod bitwise_precedence;
mod constant_assignment_condition;
mod double_free;
mod duplicate_case;
mod duplicate_condition;
mod empty_if_body;
mod empty_parameter_list;
mod fallthrough;
mod format_arguments;
mod free_non_heap;
mod gets;
mod identical_branches;
mod identical_operands;
mod lowercase_long_suffix;
mod malloc_strlen;
mod memset_swapped;
mod not_precedence;
mod return_local_address;
mod self_assignment;
mod shift_range;
mod sizeof_array_parameter;
mod sizeof_pointer_length;
mod string_comparison;
mod strncat_size;
mod strncpy_source_length;
mod unsigned_zero_comparison;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(sizeof_array_parameter::SizeofArrayParameter::new()),
        Box::new(sizeof_pointer_length::SizeofPointerLength::new()),
        Box::new(memset_swapped::MemsetSwapped::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(shift_range::ShiftRange::new()),
        Box::new(unsigned_zero_comparison::UnsignedZeroComparison::new()),
        Box::new(return_local_address::ReturnLocalAddress::new()),
        Box::new(gets::Gets::new()),
        Box::new(free_non_heap::FreeNonHeap::new()),
        Box::new(double_free::DoubleFree::new()),
        Box::new(string_comparison::StringComparison::new()),
        Box::new(empty_if_body::EmptyIfBody::new()),
        Box::new(constant_assignment_condition::ConstantAssignmentCondition::new()),
        Box::new(bitwise_precedence::BitwisePrecedence::new()),
        Box::new(strncat_size::StrncatSize::new()),
        Box::new(fallthrough::Fallthrough::new()),
        Box::new(malloc_strlen::MallocStrlen::new()),
        Box::new(not_precedence::NotPrecedence::new()),
        Box::new(assignment_in_condition::AssignmentInCondition::new()),
        Box::new(strncpy_source_length::StrncpySourceLength::new()),
        Box::new(empty_parameter_list::EmptyParameterList::new()),
        Box::new(lowercase_long_suffix::LowercaseLongSuffix::new()),
    ]
}

/// Metadata of a rule in the `tx0/c` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/c:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}

/// Functions of the C library that the rules know by name. A file that defines one of
/// them as a macro, or declares something else of the name, has its own.
const LIBRARY: &[&[u8]] = &[
    b"memset",
    b"memcpy",
    b"memmove",
    b"memcmp",
    b"memchr",
    b"bzero",
    b"strcpy",
    b"strncpy",
    b"strcat",
    b"strncat",
    b"strcmp",
    b"strncmp",
    b"strcasecmp",
    b"strncasecmp",
    b"strlen",
    b"strnlen",
    b"strchr",
    b"strrchr",
    b"strstr",
    b"strdup",
    b"strndup",
    b"strtol",
    b"strtoul",
    b"strtoll",
    b"strtoull",
    b"strtod",
    b"atoi",
    b"atol",
    b"printf",
    b"fprintf",
    b"sprintf",
    b"snprintf",
    b"dprintf",
    b"vprintf",
    b"vfprintf",
    b"vsprintf",
    b"vsnprintf",
    b"puts",
    b"fputs",
    b"fwrite",
    b"fread",
    b"fopen",
    b"fclose",
    b"malloc",
    b"calloc",
    b"realloc",
    b"free",
    b"abs",
    b"labs",
    b"exit",
    b"abort",
    b"qsort",
    b"bsearch",
    b"gets",
    b"fgets",
    b"strlcpy",
    b"strlcat",
];

/// Whether a name certainly calls a function rather than a macro that may treat its
/// arguments differently: a function of the C library, or one the file declares, and in
/// either case not a macro defined in the file.
pub(crate) fn known_function(scopes: &Scopes<'_>, name: &[u8]) -> bool {
    if scopes.is_macro(name) {
        return false;
    }
    scopes.declares_function(name) || (LIBRARY.contains(&name) && !scopes.mentions(name))
}

/// Whether a call by this name is the C library's function of that name: the file neither
/// defines it as a macro nor declares anything of the name.
pub(crate) fn library_function(scopes: &Scopes<'_>, name: &[u8]) -> bool {
    !scopes.mentions(name)
}

/// Whether code can be judged as written: it is not given to a macro, it has no directive
/// inside, and the parser did not have to recover around it.
pub(crate) fn as_written(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    !in_macro_use(node, |name| known_function(scopes, name)) && !has_directive(node) && !recovered(node)
}

/// Whether every name in an expression refers to a declaration in the file, and none to a
/// macro or to something declared elsewhere.
pub(crate) fn names_resolve(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr)
        .chain(expr.descendants())
        .filter(|n| n.kind() == tx0_c::kind::NAME_REF)
        .all(|n| matches!(scopes.resolve(n), Target::Decl(_)))
}
