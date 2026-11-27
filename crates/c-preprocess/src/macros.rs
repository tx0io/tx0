//! Macro definitions and hide sets.

use crate::intern::{FxMap, Sym};
use crate::token::{Loc, Token};

/// Macros the preprocessor implements itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Builtin {
    File,
    FileName,
    BaseFile,
    Line,
    Counter,
    IncludeLevel,
    Date,
    Time,
    Timestamp,
    HasInclude,
    HasIncludeNext,
    HasEmbed,
    HasAttribute,
    HasCppAttribute,
    HasCAttribute,
    HasBuiltinFunction,
    HasFeature,
    HasExtension,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Shape {
    Object,
    Function { params: Vec<Sym>, variadic: bool },
    Builtin(Builtin),
}

/// No parameter: the value of [`Macro::params`] for tokens that are not parameters.
pub(crate) const NOT_PARAM: u16 = u16::MAX;

/// A macro definition. Two definitions are equal when they are the same text at the same
/// place, which is what the cache of headers compares.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Macro {
    pub(crate) name: Sym,
    pub(crate) shape: Shape,
    pub(crate) body: Vec<Token>,
    /// For each token of the body, the index of the parameter it names, or [`NOT_PARAM`].
    pub(crate) params: Vec<u16>,
    /// The location of the name in the definition.
    pub(crate) loc: Loc,
}

impl Macro {
    pub(crate) fn builtin(name: Sym, builtin: Builtin) -> Self {
        Self { name, shape: Shape::Builtin(builtin), body: Vec::new(), params: Vec::new(), loc: Loc(0) }
    }
}

/// Hide sets, interned: each set of macro names has a number, zero for the empty set.
#[derive(Debug)]
pub(crate) struct HideSets {
    sets: Vec<Box<[Sym]>>,
    ids: FxMap<Box<[Sym]>, u32>,
    added: FxMap<(u32, Sym), u32>,
    unions: FxMap<(u32, u32), u32>,
    intersections: FxMap<(u32, u32), u32>,
}

impl HideSets {
    pub(crate) fn new() -> Self {
        let mut sets = Self {
            sets: Vec::new(),
            ids: FxMap::default(),
            added: FxMap::default(),
            unions: FxMap::default(),
            intersections: FxMap::default(),
        };
        sets.intern(Vec::new());
        sets
    }

    fn intern(&mut self, set: Vec<Sym>) -> u32 {
        if let Some(&id) = self.ids.get(set.as_slice()) {
            return id;
        }
        let id = u32::try_from(self.sets.len()).expect("fewer than 2^32 hide sets");
        let set: Box<[Sym]> = set.into();
        self.sets.push(set.clone());
        self.ids.insert(set, id);
        id
    }

    #[inline]
    pub(crate) fn contains(&self, set: u32, name: Sym) -> bool {
        set != 0 && self.sets[set as usize].binary_search(&name).is_ok()
    }

    pub(crate) fn add(&mut self, set: u32, name: Sym) -> u32 {
        if let Some(&id) = self.added.get(&(set, name)) {
            return id;
        }
        let mut items = self.sets[set as usize].to_vec();
        if let Err(at) = items.binary_search(&name) {
            items.insert(at, name);
        }
        let id = self.intern(items);
        self.added.insert((set, name), id);
        id
    }

    #[allow(clippy::many_single_char_names)]
    pub(crate) fn union(&mut self, a: u32, b: u32) -> u32 {
        if a == 0 || a == b {
            return b;
        }
        if b == 0 {
            return a;
        }
        let key = (a.min(b), a.max(b));
        if let Some(&id) = self.unions.get(&key) {
            return id;
        }
        let (x, y) = (&self.sets[a as usize], &self.sets[b as usize]);
        let mut items = Vec::with_capacity(x.len() + y.len());
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if j == y.len() || i < x.len() && x[i] < y[j] {
                items.push(x[i]);
                i += 1;
            } else if i == x.len() || y[j] < x[i] {
                items.push(y[j]);
                j += 1;
            } else {
                items.push(x[i]);
                i += 1;
                j += 1;
            }
        }
        let id = self.intern(items);
        self.unions.insert(key, id);
        id
    }

    pub(crate) fn intersect(&mut self, a: u32, b: u32) -> u32 {
        if a == b {
            return a;
        }
        if a == 0 || b == 0 {
            return 0;
        }
        let key = (a.min(b), a.max(b));
        if let Some(&id) = self.intersections.get(&key) {
            return id;
        }
        let y = &self.sets[b as usize];
        let items: Vec<Sym> =
            self.sets[a as usize].iter().copied().filter(|s| y.binary_search(s).is_ok()).collect();
        let id = self.intern(items);
        self.intersections.insert(key, id);
        id
    }
}
