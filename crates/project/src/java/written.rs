//! Types as written, with type arguments: the text of a summary or of a signature file,
//! parsed into a small tree before its names are resolved.

/// A primitive type, or `void`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Prim {
    Boolean,
    Byte,
    Short,
    Char,
    Int,
    Long,
    Float,
    Double,
    Void,
}

impl Prim {
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "boolean" => Self::Boolean,
            "byte" => Self::Byte,
            "short" => Self::Short,
            "char" => Self::Char,
            "int" => Self::Int,
            "long" => Self::Long,
            "float" => Self::Float,
            "double" => Self::Double,
            "void" => Self::Void,
            _ => return None,
        })
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Byte => "byte",
            Self::Short => "short",
            Self::Char => "char",
            Self::Int => "int",
            Self::Long => "long",
            Self::Float => "float",
            Self::Double => "double",
            Self::Void => "void",
        }
    }

    /// The class that boxes values of the type, by qualified name.
    #[must_use]
    pub fn boxed(self) -> Option<&'static str> {
        Some(match self {
            Self::Boolean => "java.lang.Boolean",
            Self::Byte => "java.lang.Byte",
            Self::Short => "java.lang.Short",
            Self::Char => "java.lang.Character",
            Self::Int => "java.lang.Integer",
            Self::Long => "java.lang.Long",
            Self::Float => "java.lang.Float",
            Self::Double => "java.lang.Double",
            Self::Void => return None,
        })
    }

    /// The primitive a box class holds.
    #[must_use]
    pub fn unboxed(qualified: &str) -> Option<Self> {
        Some(match qualified {
            "java.lang.Boolean" => Self::Boolean,
            "java.lang.Byte" => Self::Byte,
            "java.lang.Short" => Self::Short,
            "java.lang.Character" => Self::Char,
            "java.lang.Integer" => Self::Int,
            "java.lang.Long" => Self::Long,
            "java.lang.Float" => Self::Float,
            "java.lang.Double" => Self::Double,
            _ => return None,
        })
    }

    /// Whether a value of this type converts to `to` by identity or widening (JLS 5.1.2).
    #[must_use]
    pub fn widens_to(self, to: Self) -> bool {
        use Prim::{Byte, Char, Double, Float, Int, Long, Short};
        self == to
            || matches!(
                (self, to),
                (Byte, Short | Int | Long | Float | Double)
                    | (Short | Char, Int | Long | Float | Double)
                    | (Int, Long | Float | Double)
                    | (Long, Float | Double)
                    | (Float, Double)
            )
    }
}

/// A type as written.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Written {
    Prim(Prim),
    /// A class or interface name, with type arguments.
    Named(Box<str>, Vec<Written>),
    /// A type variable: in summaries a name written with a leading `'`.
    Var(Box<str>),
    Array(Box<Written>),
    /// `? extends T` gives `Some(T)`; `?` and `? super T` give `None`.
    Wildcard(Option<Box<Written>>),
}

impl Written {
    /// Parses a type such as `Map<String, List<'T>>[]`, `int`, `? extends Number` or
    /// `java.util.Map.Entry<K, V>`. Names that `is_var` accepts are type variables, as are
    /// names written with a leading `'`. `...` counts as one array dimension. `None` if the
    /// text is not a type.
    #[must_use]
    pub fn parse(text: &str, is_var: &dyn Fn(&str) -> bool) -> Option<Self> {
        let tokens = tokenize(text)?;
        let mut p = Parser { tokens: &tokens, at: 0, is_var, depth: 0 };
        let ty = p.ty()?;
        (p.at == tokens.len()).then_some(ty)
    }

    /// The name of a named type, or of the element of an array of one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Named(n, _) => Some(n),
            Self::Array(e) => e.name(),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok<'a> {
    Name(&'a str),
    Var(&'a str),
    Lt,
    Gt,
    Comma,
    Dims,
    Question,
}

fn tokenize(text: &str) -> Option<Vec<Tok<'_>>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'<' => {
                out.push(Tok::Lt);
                i += 1;
            }
            b'>' => {
                out.push(Tok::Gt);
                i += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            b'?' => {
                out.push(Tok::Question);
                i += 1;
            }
            b'[' => {
                let close = bytes.get(i + 1..)?.iter().position(|&b| b == b']')?;
                out.push(Tok::Dims);
                i += close + 2;
            }
            b'.' if text.get(i..i + 3) == Some("...") => {
                out.push(Tok::Dims);
                i += 3;
            }
            b'@' => return None,
            _ => {
                let var = c == b'\'';
                let start = if var { i + 1 } else { i };
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'_'
                        || bytes[end] == b'$'
                        || bytes[end] >= 0x80
                        || (bytes[end] == b'.' && text.get(end..end + 3) != Some("...")))
                {
                    end += 1;
                }
                if end == start {
                    return None;
                }
                let word = text.get(start..end)?.trim_end_matches('.');
                out.push(if var { Tok::Var(word) } else { Tok::Name(word) });
                i = end;
            }
        }
    }
    Some(out)
}

struct Parser<'t, 'a> {
    tokens: &'t [Tok<'a>],
    at: usize,
    is_var: &'t dyn Fn(&str) -> bool,
    depth: u32,
}

impl<'t, 'a> Parser<'t, 'a> {
    fn peek(&self) -> Option<&'t Tok<'a>> {
        self.tokens.get(self.at)
    }

    fn ty(&mut self) -> Option<Written> {
        self.depth += 1;
        if self.depth > 32 {
            return None;
        }
        let base = match *self.peek()? {
            Tok::Question => {
                self.at += 1;
                match self.peek() {
                    Some(Tok::Name("extends")) => {
                        self.at += 1;
                        Written::Wildcard(Some(Box::new(self.ty()?)))
                    }
                    Some(Tok::Name("super")) => {
                        self.at += 1;
                        self.ty()?;
                        Written::Wildcard(None)
                    }
                    _ => Written::Wildcard(None),
                }
            }
            Tok::Var(name) => {
                self.at += 1;
                Written::Var(name.into())
            }
            Tok::Name(name) => {
                self.at += 1;
                let mut args = Vec::new();
                if self.peek() == Some(&Tok::Lt) {
                    self.at += 1;
                    if self.peek() == Some(&Tok::Gt) {
                        self.at += 1;
                    } else {
                        loop {
                            args.push(self.ty()?);
                            match self.peek()? {
                                Tok::Comma => self.at += 1,
                                Tok::Gt => {
                                    self.at += 1;
                                    break;
                                }
                                _ => return None,
                            }
                        }
                    }
                }
                if let Some(p) = Prim::of(name)
                    && args.is_empty()
                {
                    Written::Prim(p)
                } else if args.is_empty() && (self.is_var)(name) {
                    Written::Var(name.into())
                } else {
                    Written::Named(name.into(), args)
                }
            }
            _ => return None,
        };
        let mut ty = base;
        while self.peek() == Some(&Tok::Dims) {
            self.at += 1;
            ty = Written::Array(Box::new(ty));
        }
        self.depth -= 1;
        Some(ty)
    }
}
