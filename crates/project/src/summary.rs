//! What one file declares and what it uses from other files, without its bodies.
//!
//! A [`Summary`] is extracted by a language pack in the same pass that runs the file's
//! rules, from the same tree. It holds plain records: types with their supertypes and
//! members, top-level functions, imports, exports and the few uses inside bodies that rules
//! of the second phase check against other files, such as calls on a variable of a declared
//! type. Every name is an index into the summary's own string table, so a summary is a
//! handful of flat arrays of integers and one block of text.
//!
//! Positions are kept apart from the records, in [`Anchor`]s. The fingerprints of a summary
//! leave them out, so moving code or editing a body changes the anchors but not the
//! fingerprints, and nothing that depends on the summary has to be checked again.

use std::collections::HashMap;

use tx0_fingerprint::{Fingerprint, StableHasher};

/// A name in a summary's string table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Str(pub(crate) u32);

/// Marks the absence of an index, such as the enclosing type of a top-level type.
pub const NONE: u32 = u32::MAX;

/// The languages whose files share one project view. Files of different families never see
/// each other's declarations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    Java = 1,
    /// JavaScript and TypeScript, in all their dialects.
    Ecma = 2,
    Go = 3,
    Python = 4,
    C = 5,
    Php = 6,
    CSharp = 7,
}

impl Family {
    pub(crate) fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Java,
            2 => Self::Ecma,
            3 => Self::Go,
            4 => Self::Python,
            5 => Self::C,
            6 => Self::Php,
            7 => Self::CSharp,
            _ => return None,
        })
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Java => "java",
            Self::Ecma => "ecma",
            Self::Go => "go",
            Self::Python => "python",
            Self::C => "c",
            Self::Php => "php",
            Self::CSharp => "csharp",
        }
    }
}

/// The kind of a type declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeKind {
    Class = 1,
    Interface = 2,
    Enum = 3,
    Record = 4,
    Annotation = 5,
    /// A C or Go struct.
    Struct = 6,
    /// A type alias or `typedef`.
    Alias = 7,
    /// A TypeScript namespace.
    Namespace = 8,
}

impl TypeKind {
    pub(crate) fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Class,
            2 => Self::Interface,
            3 => Self::Enum,
            4 => Self::Record,
            5 => Self::Annotation,
            6 => Self::Struct,
            7 => Self::Alias,
            8 => Self::Namespace,
            _ => return None,
        })
    }
}

/// The kind of a member, or of a top-level function or variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemberKind {
    Method = 1,
    Constructor = 2,
    Field = 3,
    EnumConstant = 4,
    Function = 5,
    Variable = 6,
}

impl MemberKind {
    pub(crate) fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Method,
            2 => Self::Constructor,
            3 => Self::Field,
            4 => Self::EnumConstant,
            5 => Self::Function,
            6 => Self::Variable,
            _ => return None,
        })
    }
}

/// How a type names a supertype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SuperKind {
    Extends = 1,
    Implements = 2,
}

/// What an export makes visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExportKind {
    /// A declaration with an export modifier, or `export { local as name }`.
    Local = 1,
    /// `export { name } from "m"` or `export { orig as name } from "m"`: `local` is the
    /// name in the other module.
    Reexport = 2,
    /// `export * from "m"`: every name of the other module but its default.
    ReexportAll = 3,
    /// `export * as name from "m"`.
    Namespace = 4,
}

impl ExportKind {
    pub(crate) fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Local,
            2 => Self::Reexport,
            3 => Self::ReexportAll,
            4 => Self::Namespace,
            _ => return None,
        })
    }
}

/// A use inside a body that the second phase can check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RefKind {
    /// `x.name(...)` where `x` has the declared type `owner`, a type name as written.
    Call = 1,
    /// `name(...)` without a receiver, inside the type `ctx`.
    LocalCall = 2,
    /// `Owner.name(...)` where `Owner` is a type name as written.
    StaticCall = 3,
    /// `super.name(...)` inside the type `ctx`.
    SuperCall = 4,
}

impl RefKind {
    pub(crate) fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Call,
            2 => Self::LocalCall,
            3 => Self::StaticCall,
            4 => Self::SuperCall,
            _ => return None,
        })
    }
}

/// Flags of declarations, imports and files. Which ones apply depends on the record.
pub mod flag {
    // Declarations.
    pub const PUBLIC: u32 = 1;
    pub const PROTECTED: u32 = 1 << 1;
    pub const PRIVATE: u32 = 1 << 2;
    pub const STATIC: u32 = 1 << 3;
    pub const ABSTRACT: u32 = 1 << 4;
    pub const FINAL: u32 = 1 << 5;
    /// An interface method with a body.
    pub const DEFAULT: u32 = 1 << 6;
    /// Says that it overrides, as Java's `@Override`.
    pub const OVERRIDE: u32 = 1 << 7;
    /// The body calls the member of the same name of the superclass, as `super.equals(o)`.
    pub const CALLS_SUPER: u32 = 1 << 8;
    pub const VARARGS: u32 = 1 << 9;
    /// A tool adds members the source does not show, as Lombok's annotations do.
    pub const GENERATED_MEMBERS: u32 = 1 << 10;
    /// A member the language declares implicitly, as the accessor of a record component.
    pub const IMPLICIT: u32 = 1 << 11;
    /// An enum whose constants have bodies of their own.
    pub const CONSTANT_BODIES: u32 = 1 << 12;
    pub const SEALED: u32 = 1 << 13;
    /// Declared in a test source.
    pub const TEST: u32 = 1 << 14;
    /// A member that is a type-level name only, such as an exported interface.
    pub const TYPE_ONLY: u32 = 1 << 15;
    pub const TRANSIENT: u32 = 1 << 16;
    pub const SYNCHRONIZED: u32 = 1 << 17;
    /// Marked deprecated, as Java's `@Deprecated`.
    pub const DEPRECATED: u32 = 1 << 18;
    /// Marked for removal, as `@Deprecated(forRemoval = true)`.
    pub const FOR_REMOVAL: u32 = 1 << 19;
    /// A member that objects of the type may lack, as TypeScript's `name?: T`.
    pub const OPTIONAL: u32 = 1 << 26;

    // Imports.
    /// Java `import static`.
    pub const IMPORT_STATIC: u32 = 1 << 20;
    /// Java `import p.*`.
    pub const ON_DEMAND: u32 = 1 << 21;
    /// `export ... from`: the import exists to pass names on.
    pub const REEXPORT: u32 = 1 << 22;
    /// `import("m")`.
    pub const DYNAMIC: u32 = 1 << 23;
    /// `require("m")` or `import x = require("m")`.
    pub const REQUIRE: u32 = 1 << 24;
    /// `declare module "m" { ... }`, which adds to the exports of `m`.
    pub const AUGMENT: u32 = 1 << 25;

    // Files.
    /// The file has syntax errors: what it declares may be incomplete.
    pub const INCOMPLETE: u32 = 1;
    /// The file's exports cannot be listed from its syntax, as with `module.exports`.
    pub const OPEN_EXPORTS: u32 = 1 << 1;
    /// The file is a test source.
    pub const TEST_FILE: u32 = 1 << 2;
    /// A declaration file, which describes code that lives elsewhere.
    pub const DECLARATION_FILE: u32 = 1 << 3;
}

/// A type declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeDecl {
    pub name: Str,
    /// The index of the enclosing type in [`Summary::types`], or [`NONE`].
    pub outer: u32,
    pub kind: TypeKind,
    pub flags: u32,
    /// The range of its supertypes in [`Summary::supers`].
    pub supers: (u32, u32),
    /// The range of its members in [`Summary::members`].
    pub members: (u32, u32),
    pub anchor: u32,
    /// The names of its type parameters, separated by commas, as `K,V`, or empty.
    pub tparams: Str,
}

/// A supertype as written in the source, such as `Map.Entry` or `java.io.Serializable`,
/// without type arguments. The project view resolves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Super {
    pub name: Str,
    pub kind: SuperKind,
    /// The supertype with its type arguments, as `Comparable<Money>`, or empty when it has
    /// none.
    pub generic: Str,
}

/// A member of a type, or a top-level function or variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: Str,
    pub kind: MemberKind,
    pub flags: u32,
    /// The declared type or return type as written, or empty.
    pub ty: Str,
    /// The range of its parameter types in [`Summary::params`].
    pub params: (u32, u32),
    pub anchor: u32,
    /// The declared type with its type arguments, as `List<String>`, or empty when it is
    /// `ty`.
    pub generic: Str,
}

/// One imported name. `name` is the name in the other module: `*` for the whole module, as
/// a namespace import, `require` or a Java import on demand, empty for an import only for
/// its effects, `default` for a default import. `local` is the name it gets in this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Import {
    /// The module or package as written: `./util`, `java.util.List`, `java.util`.
    pub module: Str,
    pub name: Str,
    pub local: Str,
    pub flags: u32,
    pub anchor: u32,
}

/// One exported name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// The name other modules import, `default` for a default export, empty for
    /// `export *`.
    pub name: Str,
    /// The name in this module or, for a re-export, in the other module.
    pub local: Str,
    /// For re-exports, the module as written.
    pub from: Str,
    pub kind: ExportKind,
    pub flags: u32,
    pub anchor: u32,
}

/// A use inside a body, see [`RefKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ref {
    pub kind: RefKind,
    /// The innermost type around the use, in [`Summary::types`], or [`NONE`].
    pub ctx: u32,
    /// The type name as written, for [`RefKind::Call`] and [`RefKind::StaticCall`].
    pub owner: Str,
    pub name: Str,
    pub arity: u32,
    pub anchor: u32,
}

/// The flow record of one function, for taint analysis: its key and two parts of opaque
/// bytes, the interface other files read and the local part with anchors of this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlowEntry {
    /// How the language pack names the function for resolution.
    pub key: Str,
    /// Ranges in [`Summary::flow_bytes`].
    pub interface: (u32, u32),
    pub local: (u32, u32),
}

/// The kind of an [`Expr`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExprKind {
    /// A value whose type the file states: `text` is the type as written, with type
    /// arguments, such as a local variable's declared type or a literal's type.
    Typed = 1,
    /// A simple name the file does not declare as a local or a field of its own types:
    /// `text` is the name, looked up as a field of the type `ctx` and the types around it.
    Name = 2,
    /// `a.text`: a field of the value of the expression `a`.
    Field = 3,
    /// `a.text(args)`, or `text(args)` inside the type `ctx` when `a` is [`NONE`].
    Call = 4,
    /// A type used as a receiver, as in `Math.max(...)`: `text` is the type as written.
    TypeName = 5,
    /// `new text(args)`: `text` is the type as written, with type arguments.
    New = 6,
    /// `this` inside the type `ctx`.
    This = 7,
    /// `super` inside the type `ctx`.
    Super = 8,
    /// A value of a type the file does not show.
    Unknown = 9,
    /// The element of the array value of `a`.
    Element = 10,
}

impl ExprKind {
    pub(crate) fn from_u32(n: u32) -> Option<Self> {
        Some(match n {
            1 => Self::Typed,
            2 => Self::Name,
            3 => Self::Field,
            4 => Self::Call,
            5 => Self::TypeName,
            6 => Self::New,
            7 => Self::This,
            8 => Self::Super,
            9 => Self::Unknown,
            10 => Self::Element,
            _ => return None,
        })
    }
}

/// An expression in a body, in the form the second phase can type with the declarations of
/// other files: names, fields, calls and instance creations, with the types the file
/// states. Expressions refer to each other by index in [`Summary::exprs`], and each is
/// written after the expressions it is built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    /// The innermost type around the expression, in [`Summary::types`], or [`NONE`].
    pub ctx: u32,
    /// The expression it is built on, or [`NONE`].
    pub a: u32,
    pub text: Str,
    /// The range of its arguments in [`Summary::expr_args`].
    pub args: (u32, u32),
}

/// A use inside a body that a rule of the second phase checks with the types of its
/// expressions. What `kind` means is up to the language pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub kind: u32,
    /// The innermost type around the use, in [`Summary::types`], or [`NONE`].
    pub ctx: u32,
    pub name: Str,
    /// The range of its expressions in [`Summary::expr_args`].
    pub args: (u32, u32),
    pub anchor: u32,
}

/// Where a record is in the file: the span to report and the symbol around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub start: u32,
    pub end: u32,
    /// Zero-based.
    pub line: u32,
    pub symbol: Str,
    /// A hash of the words of the text at the anchor, for the identity of a finding outside
    /// any symbol, see [`anchor_text`].
    pub text: u64,
}

/// A hash of the words of the first line of `text`, its runs of whitespace collapsed: the
/// same for the same code wherever it is and however it is indented, and for comments
/// written on lines of their own inside it.
#[must_use]
pub fn anchor_text(text: &str) -> u64 {
    let mut hasher = StableHasher::new("tx0 anchor text");
    for word in text.lines().next().unwrap_or("").split_whitespace() {
        hasher.write(word);
    }
    let print = hasher.finish();
    let bytes = print.as_bytes();
    u64::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]])
}

/// The text of a summary's names: one block, cut at the given ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Strings {
    pub(crate) text: String,
    pub(crate) ends: Vec<u32>,
}

impl Strings {
    pub(crate) fn get(&self, s: Str) -> &str {
        let i = s.0 as usize;
        let start = if i == 0 { 0 } else { self.ends.get(i - 1).copied().unwrap_or(0) as usize };
        let end = self.ends.get(i).copied().unwrap_or(0) as usize;
        self.text.get(start..end).unwrap_or("")
    }
}

/// See the [module documentation](self).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub family: Family,
    /// File flags, see [`flag`].
    pub flags: u32,
    /// The Java package, or the path of an ECMAScript module.
    pub module: Str,
    pub(crate) strings: Strings,
    pub types: Vec<TypeDecl>,
    pub supers: Vec<Super>,
    pub members: Vec<Member>,
    /// The range of top-level functions and variables in `members`.
    pub top: (u32, u32),
    pub params: Vec<Str>,
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
    pub refs: Vec<Ref>,
    pub exprs: Vec<Expr>,
    /// The arguments of expressions and the expressions of uses, as indexes in `exprs`.
    pub expr_args: Vec<u32>,
    pub uses: Vec<Use>,
    pub anchors: Vec<Anchor>,
    /// Flow records of the file's functions, see [`FlowEntry`].
    pub flows: Vec<FlowEntry>,
    pub flow_bytes: Vec<u8>,
    pub(crate) prints: Prints,
}

/// The fingerprints of the parts of a summary, positions left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prints {
    /// What other files can see: types, members, top-level functions and exports.
    pub(crate) interface: Fingerprint,
    pub(crate) imports: Fingerprint,
    pub(crate) refs: Fingerprint,
    /// The flow records, anchors included but not their positions.
    pub(crate) flows: Fingerprint,
}

impl Prints {
    fn print(&self) -> Fingerprint {
        let mut h = StableHasher::new("tx0 project summary v2");
        h.write(&self.interface);
        h.write(&self.imports);
        h.write(&self.refs);
        h.write(&self.flows);
        h.finish()
    }
}

impl Summary {
    /// The text of a name.
    #[must_use]
    pub fn str(&self, s: Str) -> &str {
        self.strings.get(s)
    }

    /// The members of a type.
    #[must_use]
    pub fn members_of(&self, ty: &TypeDecl) -> &[Member] {
        self.members.get(ty.members.0 as usize..ty.members.1 as usize).unwrap_or(&[])
    }

    /// The supertypes of a type, as written.
    #[must_use]
    pub fn supers_of(&self, ty: &TypeDecl) -> &[Super] {
        self.supers.get(ty.supers.0 as usize..ty.supers.1 as usize).unwrap_or(&[])
    }

    /// The parameter types of a member, as written.
    #[must_use]
    pub fn params_of(&self, member: &Member) -> &[Str] {
        self.params.get(member.params.0 as usize..member.params.1 as usize).unwrap_or(&[])
    }

    /// The arguments of an expression.
    #[must_use]
    pub fn args_of(&self, expr: &Expr) -> &[u32] {
        self.expr_args.get(expr.args.0 as usize..expr.args.1 as usize).unwrap_or(&[])
    }

    /// The expressions of a use.
    #[must_use]
    pub fn use_args(&self, u: &Use) -> &[u32] {
        self.expr_args.get(u.args.0 as usize..u.args.1 as usize).unwrap_or(&[])
    }

    /// The type parameters of a type declaration, in order.
    pub fn tparams_of(&self, ty: &TypeDecl) -> impl Iterator<Item = &str> {
        self.str(ty.tparams).split(',').filter(|p| !p.is_empty())
    }

    /// The top-level functions and variables.
    #[must_use]
    pub fn top_members(&self) -> &[Member] {
        self.members.get(self.top.0 as usize..self.top.1 as usize).unwrap_or(&[])
    }

    #[must_use]
    pub fn anchor(&self, i: u32) -> Option<&Anchor> {
        self.anchors.get(i as usize)
    }

    /// The name of a type with the names of the types around it, as `Outer.Inner`.
    #[must_use]
    pub fn nested_name(&self, ty: u32) -> String {
        let mut names = Vec::new();
        let mut at = ty;
        while let Some(decl) = self.types.get(at as usize) {
            names.push(self.str(decl.name));
            at = decl.outer;
            if names.len() > self.types.len() {
                break;
            }
        }
        names.reverse();
        names.join(".")
    }

    /// The fully qualified name of a type: the module, if any, and the nested name.
    #[must_use]
    pub fn qualified_name(&self, ty: u32) -> String {
        let module = self.str(self.module);
        let nested = self.nested_name(ty);
        if module.is_empty() { nested } else { format!("{module}.{nested}") }
    }

    /// Whether the file has this flag, see [`flag`].
    #[must_use]
    pub fn has(&self, file_flag: u32) -> bool {
        self.flags & file_flag != 0
    }

    /// What other files can see of this one. It changes only when a declaration changes.
    #[must_use]
    pub fn interface_print(&self) -> Fingerprint {
        self.prints.interface
    }

    /// The imports of the file.
    #[must_use]
    pub fn imports_print(&self) -> Fingerprint {
        self.prints.imports
    }

    /// The uses inside bodies that the second phase checks.
    #[must_use]
    pub fn refs_print(&self) -> Fingerprint {
        self.prints.refs
    }

    /// Everything the second phase can read of this file, positions left out.
    #[must_use]
    pub fn print(&self) -> Fingerprint {
        self.prints.print()
    }

    /// The [`Summary::print`] of the summary `bytes` encode, as [`Summary::encode`] wrote
    /// them, read from their header without decoding the rest; `None` if they do not start
    /// as a summary of this version does.
    #[must_use]
    pub fn print_of(bytes: &[u8]) -> Option<Fingerprint> {
        crate::encode::summary_prints(bytes).map(|prints| prints.print())
    }

    /// The key of a flow record.
    #[must_use]
    pub fn flow_key(&self, flow: &FlowEntry) -> &str {
        self.str(flow.key)
    }

    /// The interface part of a flow record.
    #[must_use]
    pub fn flow_interface(&self, flow: &FlowEntry) -> &[u8] {
        self.flow_bytes.get(flow.interface.0 as usize..flow.interface.1 as usize).unwrap_or(&[])
    }

    /// The local part of a flow record.
    #[must_use]
    pub fn flow_local(&self, flow: &FlowEntry) -> &[u8] {
        self.flow_bytes.get(flow.local.0 as usize..flow.local.1 as usize).unwrap_or(&[])
    }

    /// A fingerprint of one type declaration with its supertypes as written and its
    /// members, positions left out.
    #[must_use]
    pub fn type_print(&self, ty: u32) -> Fingerprint {
        let mut c = Canon::default();
        if let Some(decl) = self.types.get(ty as usize) {
            self.canon_type(&mut c, decl);
        }
        Fingerprint::of_bytes("tx0 project type v2", &c.0)
    }

    fn canon_type(&self, c: &mut Canon, decl: &TypeDecl) {
        c.str(self.str(decl.name));
        c.u32(decl.outer);
        c.u32(decl.kind as u32);
        c.u32(decl.flags);
        c.str(self.str(decl.tparams));
        let supers = self.supers_of(decl);
        c.len(supers.len());
        for s in supers {
            c.str(self.str(s.name));
            c.u32(s.kind as u32);
            c.str(self.str(s.generic));
        }
        let members = self.members_of(decl);
        c.len(members.len());
        for m in members {
            self.canon_member(c, m);
        }
    }

    fn canon_member(&self, c: &mut Canon, m: &Member) {
        c.str(self.str(m.name));
        c.u32(m.kind as u32);
        c.u32(m.flags);
        c.str(self.str(m.ty));
        c.str(self.str(m.generic));
        let params = self.params_of(m);
        c.len(params.len());
        for p in params {
            c.str(self.str(*p));
        }
    }

    /// The fingerprints of the parts of the summary, each over a canonical encoding of its
    /// records with names as text and without positions.
    pub(crate) fn compute_prints(&self) -> Prints {
        let mut c = Canon::default();
        c.u32(self.family as u32);
        c.u32(self.flags);
        c.str(self.str(self.module));
        c.len(self.types.len());
        for decl in &self.types {
            self.canon_type(&mut c, decl);
        }
        let top = self.top_members();
        c.len(top.len());
        for m in top {
            self.canon_member(&mut c, m);
        }
        c.len(self.exports.len());
        for e in &self.exports {
            c.str(self.str(e.name));
            c.str(self.str(e.local));
            c.str(self.str(e.from));
            c.u32(e.kind as u32);
            c.u32(e.flags);
        }
        let interface = Fingerprint::of_bytes("tx0 project interface v2", &c.0);

        c.0.clear();
        c.len(self.imports.len());
        for i in &self.imports {
            c.str(self.str(i.module));
            c.str(self.str(i.name));
            c.str(self.str(i.local));
            c.u32(i.flags);
        }
        let imports = Fingerprint::of_bytes("tx0 project imports v2", &c.0);

        c.0.clear();
        c.len(self.refs.len());
        for r in &self.refs {
            c.u32(r.kind as u32);
            c.u32(r.ctx);
            c.str(self.str(r.owner));
            c.str(self.str(r.name));
            c.u32(r.arity);
        }
        c.len(self.exprs.len());
        for e in &self.exprs {
            c.u32(e.kind as u32);
            c.u32(e.ctx);
            c.u32(e.a);
            c.str(self.str(e.text));
            c.u32(e.args.0);
            c.u32(e.args.1);
        }
        c.len(self.expr_args.len());
        for a in &self.expr_args {
            c.u32(*a);
        }
        c.len(self.uses.len());
        for u in &self.uses {
            c.u32(u.kind);
            c.u32(u.ctx);
            c.str(self.str(u.name));
            c.u32(u.args.0);
            c.u32(u.args.1);
        }
        let refs = Fingerprint::of_bytes("tx0 project refs v2", &c.0);

        c.0.clear();
        c.len(self.flows.len());
        for f in &self.flows {
            c.str(self.str(f.key));
            c.bytes(self.flow_interface(f));
            c.bytes(self.flow_local(f));
        }
        let flows = Fingerprint::of_bytes("tx0 project flows v1", &c.0);
        Prints { interface, imports, refs, flows }
    }

    /// The memory each part of the summary holds, in bytes, for measurements.
    #[must_use]
    pub fn heap_parts(&self) -> [(&'static str, usize); 6] {
        use std::mem::size_of;
        [
            ("names", self.strings.text.capacity() + self.strings.ends.capacity() * 4),
            (
                "declarations",
                self.types.capacity() * size_of::<TypeDecl>()
                    + self.supers.capacity() * size_of::<Super>()
                    + self.members.capacity() * size_of::<Member>()
                    + self.params.capacity() * 4,
            ),
            ("imports", self.imports.capacity() * size_of::<Import>()),
            ("exports", self.exports.capacity() * size_of::<Export>()),
            (
                "uses",
                self.refs.capacity() * size_of::<Ref>()
                    + self.exprs.capacity() * size_of::<Expr>()
                    + self.expr_args.capacity() * 4
                    + self.uses.capacity() * size_of::<Use>(),
            ),
            ("anchors", self.anchors.capacity() * size_of::<Anchor>()),
        ]
    }

    /// The memory the summary holds, in bytes, for measurements.
    #[must_use]
    pub fn heap_size(&self) -> usize {
        use std::mem::size_of;
        self.strings.text.capacity()
            + self.strings.ends.capacity() * 4
            + self.types.capacity() * size_of::<TypeDecl>()
            + self.supers.capacity() * size_of::<Super>()
            + self.members.capacity() * size_of::<Member>()
            + self.params.capacity() * 4
            + self.imports.capacity() * size_of::<Import>()
            + self.exports.capacity() * size_of::<Export>()
            + self.refs.capacity() * size_of::<Ref>()
            + self.exprs.capacity() * size_of::<Expr>()
            + self.expr_args.capacity() * 4
            + self.uses.capacity() * size_of::<Use>()
            + self.anchors.capacity() * size_of::<Anchor>()
            + self.flows.capacity() * size_of::<FlowEntry>()
            + self.flow_bytes.capacity()
    }
}

/// A canonical encoding of records for fingerprints: little-endian words and
/// length-prefixed text, written into one buffer and hashed once.
#[derive(Default)]
struct Canon(Vec<u8>);

impl Canon {
    fn u32(&mut self, n: u32) {
        self.0.extend_from_slice(&n.to_le_bytes());
    }

    fn len(&mut self, n: usize) {
        self.u32(u32::try_from(n).unwrap_or(u32::MAX));
    }

    fn str(&mut self, s: &str) {
        self.len(s.len());
        self.0.extend_from_slice(s.as_bytes());
    }

    fn bytes(&mut self, b: &[u8]) {
        self.len(b.len());
        self.0.extend_from_slice(b);
    }
}

/// FNV-1a, for the names of one file: short keys, no adversary, and the order of the map
/// never reaches an output.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

type FnvMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Fnv>>;

/// Builds a [`Summary`] while a language pack walks a file.
#[derive(Debug)]
pub struct Builder {
    family: Family,
    flags: u32,
    module: Str,
    text: String,
    ends: Vec<u32>,
    interned: FnvMap<String, u32>,
    types: Vec<PendingType>,
    top: Vec<Member>,
    params: Vec<Str>,
    imports: Vec<Import>,
    exports: Vec<Export>,
    refs: Vec<Ref>,
    exprs: Vec<Expr>,
    expr_args: Vec<u32>,
    uses: Vec<Use>,
    anchors: Vec<Anchor>,
    flows: Vec<FlowEntry>,
    flow_bytes: Vec<u8>,
    lines: Vec<u32>,
    /// The text of the file, for [`Anchor::text`].
    source: Box<str>,
}

#[derive(Debug)]
struct PendingType {
    decl: TypeDecl,
    supers: Vec<Super>,
    members: Vec<Member>,
}

/// A member to add, see [`Builder::member`].
#[derive(Clone, Debug)]
pub struct NewMember<'a> {
    pub name: &'a str,
    pub kind: MemberKind,
    pub flags: u32,
    pub ty: &'a str,
    pub params: Vec<String>,
    pub anchor: u32,
    /// The declared type with type arguments, or empty when it is `ty`.
    pub generic: &'a str,
}

impl Builder {
    /// Starts the summary of a file of `text`, whose package or module is `module`.
    #[must_use]
    pub fn new(family: Family, module: &str, text: &str) -> Self {
        // Searching for a character uses the vectorized byte search of the standard library.
        let lines: Vec<u32> =
            text.match_indices('\n').map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX)).collect();
        let mut builder = Self {
            family,
            flags: 0,
            module: Str(0),
            text: String::new(),
            ends: Vec::new(),
            interned: FnvMap::default(),
            types: Vec::new(),
            top: Vec::new(),
            params: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
            refs: Vec::new(),
            exprs: Vec::new(),
            expr_args: Vec::new(),
            uses: Vec::new(),
            anchors: Vec::new(),
            flows: Vec::new(),
            flow_bytes: Vec::new(),
            lines,
            source: text.into(),
        };
        builder.intern("");
        builder.module = builder.intern(module);
        builder
    }

    /// Adds file flags, see [`flag`].
    pub fn set_flags(&mut self, flags: u32) {
        self.flags |= flags;
    }

    /// The index of a name in the string table, adding it if it is new.
    pub fn intern(&mut self, s: &str) -> Str {
        if let Some(&i) = self.interned.get(s) {
            return Str(i);
        }
        let i = u32::try_from(self.ends.len()).unwrap_or(u32::MAX);
        self.text.push_str(s);
        self.ends.push(u32::try_from(self.text.len()).unwrap_or(u32::MAX));
        self.interned.insert(s.to_owned(), i);
        Str(i)
    }

    /// Records a position, for a record added next.
    pub fn anchor(&mut self, start: u32, end: u32, symbol: &str) -> u32 {
        let line = u32::try_from(self.lines.partition_point(|&nl| nl < start)).unwrap_or(u32::MAX);
        let symbol = self.intern(symbol);
        let i = u32::try_from(self.anchors.len()).unwrap_or(u32::MAX);
        let text = anchor_text(self.source.get(start as usize..end as usize).unwrap_or(""));
        self.anchors.push(Anchor { start, end, line, symbol, text });
        i
    }

    /// Adds a type declared inside `outer`, or at the top level with [`NONE`].
    pub fn type_decl(&mut self, name: &str, outer: u32, kind: TypeKind, flags: u32, anchor: u32) -> u32 {
        let name = self.intern(name);
        let i = u32::try_from(self.types.len()).unwrap_or(u32::MAX);
        self.types.push(PendingType {
            decl: TypeDecl {
                name,
                outer,
                kind,
                flags,
                supers: (0, 0),
                members: (0, 0),
                anchor,
                tparams: Str(0),
            },
            supers: Vec::new(),
            members: Vec::new(),
        });
        i
    }

    /// Adds flags to a type added before.
    pub fn add_type_flags(&mut self, ty: u32, flags: u32) {
        if let Some(t) = self.types.get_mut(ty as usize) {
            t.decl.flags |= flags;
        }
    }

    pub fn supertype(&mut self, ty: u32, name: &str, kind: SuperKind) {
        self.supertype_generic(ty, name, kind, "");
    }

    /// Adds a supertype with its type arguments as written, as `Comparable<Money>`.
    pub fn supertype_generic(&mut self, ty: u32, name: &str, kind: SuperKind, generic: &str) {
        let name = self.intern(name);
        let generic = self.intern(generic);
        if let Some(t) = self.types.get_mut(ty as usize) {
            t.supers.push(Super { name, kind, generic });
        }
    }

    /// Sets the type parameters of a type added before, as `K,V`.
    pub fn type_params(&mut self, ty: u32, names: &str) {
        let names = self.intern(names);
        if let Some(t) = self.types.get_mut(ty as usize) {
            t.decl.tparams = names;
        }
    }

    /// Adds an expression and gives its index, see [`Expr`].
    pub fn expr(&mut self, kind: ExprKind, ctx: u32, a: u32, text: &str, args: &[u32]) -> u32 {
        let text = self.intern(text);
        let start = u32::try_from(self.expr_args.len()).unwrap_or(u32::MAX);
        self.expr_args.extend_from_slice(args);
        let end = u32::try_from(self.expr_args.len()).unwrap_or(u32::MAX);
        let i = u32::try_from(self.exprs.len()).unwrap_or(u32::MAX);
        self.exprs.push(Expr { kind, ctx, a, text, args: (start, end) });
        i
    }

    /// Adds a use, see [`Use`].
    pub fn use_of(&mut self, kind: u32, ctx: u32, name: &str, exprs: &[u32], anchor: u32) {
        let name = self.intern(name);
        let start = u32::try_from(self.expr_args.len()).unwrap_or(u32::MAX);
        self.expr_args.extend_from_slice(exprs);
        let end = u32::try_from(self.expr_args.len()).unwrap_or(u32::MAX);
        self.uses.push(Use { kind, ctx, name, args: (start, end), anchor });
    }

    /// Adds a member to the type `ty`, or a top-level function or variable with [`NONE`].
    pub fn member(&mut self, ty: u32, member: &NewMember<'_>) {
        let name = self.intern(member.name);
        let declared = self.intern(member.ty);
        let generic = self.intern(member.generic);
        let start = u32::try_from(self.params.len()).unwrap_or(u32::MAX);
        for p in &member.params {
            let p = self.intern(p);
            self.params.push(p);
        }
        let end = u32::try_from(self.params.len()).unwrap_or(u32::MAX);
        let record = Member {
            name,
            kind: member.kind,
            flags: member.flags,
            ty: declared,
            params: (start, end),
            anchor: member.anchor,
            generic,
        };
        match self.types.get_mut(ty as usize) {
            Some(t) => t.members.push(record),
            None => self.top.push(record),
        }
    }

    pub fn import(&mut self, module: &str, name: &str, local: &str, flags: u32, anchor: u32) {
        let module = self.intern(module);
        let name = self.intern(name);
        let local = self.intern(local);
        self.imports.push(Import { module, name, local, flags, anchor });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn export(&mut self, name: &str, local: &str, from: &str, kind: ExportKind, flags: u32, anchor: u32) {
        let name = self.intern(name);
        let local = self.intern(local);
        let from = self.intern(from);
        self.exports.push(Export { name, local, from, kind, flags, anchor });
    }

    pub fn reference(&mut self, kind: RefKind, ctx: u32, owner: &str, name: &str, arity: u32, anchor: u32) {
        let owner = self.intern(owner);
        let name = self.intern(name);
        self.refs.push(Ref { kind, ctx, owner, name, arity, anchor });
    }

    /// Adds the flow record of a function, see [`FlowEntry`].
    pub fn flow(&mut self, key: &str, interface: &[u8], local: &[u8]) {
        let key = self.intern(key);
        let at = |b: &Vec<u8>| u32::try_from(b.len()).unwrap_or(u32::MAX);
        let i0 = at(&self.flow_bytes);
        self.flow_bytes.extend_from_slice(interface);
        let i1 = at(&self.flow_bytes);
        self.flow_bytes.extend_from_slice(local);
        let l1 = at(&self.flow_bytes);
        self.flows.push(FlowEntry { key, interface: (i0, i1), local: (i1, l1) });
    }

    /// The kind of an expression added before.
    #[must_use]
    pub fn expr_kind(&self, expr: u32) -> Option<ExprKind> {
        self.exprs.get(expr as usize).map(|e| e.kind)
    }

    /// The number of types added so far.
    #[must_use]
    pub fn type_count(&self) -> u32 {
        u32::try_from(self.types.len()).unwrap_or(u32::MAX)
    }

    #[must_use]
    pub fn finish(self) -> Summary {
        let mut types = Vec::with_capacity(self.types.len());
        let mut supers = Vec::new();
        let mut members = Vec::new();
        for pending in self.types {
            let mut decl = pending.decl;
            let s0 = u32::try_from(supers.len()).unwrap_or(u32::MAX);
            supers.extend(pending.supers);
            let m0 = u32::try_from(members.len()).unwrap_or(u32::MAX);
            members.extend(pending.members);
            decl.supers = (s0, u32::try_from(supers.len()).unwrap_or(u32::MAX));
            decl.members = (m0, u32::try_from(members.len()).unwrap_or(u32::MAX));
            types.push(decl);
        }
        let t0 = u32::try_from(members.len()).unwrap_or(u32::MAX);
        members.extend(self.top);
        let top = (t0, u32::try_from(members.len()).unwrap_or(u32::MAX));
        let mut summary = Summary {
            family: self.family,
            flags: self.flags,
            module: self.module,
            strings: Strings { text: self.text, ends: self.ends },
            types,
            supers,
            members,
            top,
            params: self.params,
            imports: self.imports,
            exports: self.exports,
            refs: self.refs,
            exprs: self.exprs,
            expr_args: self.expr_args,
            uses: self.uses,
            anchors: self.anchors,
            flows: self.flows,
            flow_bytes: self.flow_bytes,
            prints: Prints {
                interface: Fingerprint::from_bytes([0; 32]),
                imports: Fingerprint::from_bytes([0; 32]),
                refs: Fingerprint::from_bytes([0; 32]),
                flows: Fingerprint::from_bytes([0; 32]),
            },
        };
        summary.shrink();
        summary.prints = summary.compute_prints();
        summary
    }
}

impl Summary {
    fn shrink(&mut self) {
        self.strings.text.shrink_to_fit();
        self.strings.ends.shrink_to_fit();
        self.types.shrink_to_fit();
        self.supers.shrink_to_fit();
        self.members.shrink_to_fit();
        self.params.shrink_to_fit();
        self.imports.shrink_to_fit();
        self.exports.shrink_to_fit();
        self.refs.shrink_to_fit();
        self.exprs.shrink_to_fit();
        self.expr_args.shrink_to_fit();
        self.uses.shrink_to_fit();
        self.anchors.shrink_to_fit();
        self.flows.shrink_to_fit();
        self.flow_bytes.shrink_to_fit();
    }
}
