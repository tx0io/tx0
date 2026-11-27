//! Generated programs: valid C++ made of fragments that cover the grammar, with fresh
//! names, numbers and layout chosen by a seed, so that tests can produce as much varied
//! input as they need.
//!
//! In a fragment, `@0` to `@9` stand for fresh names, the same digit for the same name, and
//! `#` for a small number. `defines` lists the digits of the names of functions and classes
//! that the fragment defines with a body, once for each definition, so that tests can check
//! that the parser finds them.

use tx0_testkit::Rng;

struct Fragment {
    text: &'static str,
    defines: &'static [u8],
}

const FRAGMENTS: &[Fragment] = &[
    Fragment { text: "int @0(int a, int b) { return a < b ? a : b; }\n", defines: &[0] },
    Fragment {
        text: "namespace @0 {\nstruct @1 { int x = #; double y{#}; };\nvoid @2(@1 &v) { v.x += #; }\n}\n",
        defines: &[1, 2],
    },
    Fragment {
        text: "template <typename T, int N = #>\nclass @0 : public std::vector<T> {\npublic:\n  @0() : n_(N) {}\n  explicit @0(T t) noexcept : n_(#) { (void)t; }\n  ~@0() = default;\n  T @1() const { return T{}; }\n  template <class U> U @2() const { return static_cast<U>(n_); }\nprivate:\n  int n_;\n};\n",
        defines: &[0, 0, 0, 0, 1, 2],
    },
    Fragment {
        text: "auto @0(std::vector<int> &v) -> std::size_t {\n  std::size_t s = 0;\n  for (const auto &e : v) { s += static_cast<std::size_t>(e) >> 1; }\n  auto f = [&s](int k) mutable { return s * k; };\n  return f(#);\n}\n",
        defines: &[0],
    },
    Fragment {
        text: "void @0() {\n  std::map<std::string, std::vector<int>> m;\n  for (auto &[k, v] : m) { v.push_back(#); }\n  if (auto it = m.find(\"x\"); it != m.end()) { m.erase(it); }\n}\n",
        defines: &[0],
    },
    Fragment {
        text: "struct @0 {\n  int a, b;\n  bool operator==(const @0 &o) const { return a == o.a && b == o.b; }\n  operator bool() const { return a != 0; }\n};\n",
        defines: &[0, 0, 0],
    },
    Fragment {
        text: "template <class T>\nconcept @0 = requires(T t) { { t.size() } -> std::convertible_to<std::size_t>; };\ntemplate <@0 T>\nvoid @1(T &&t) requires(sizeof(T) > #) { (void)t; }\n",
        defines: &[1],
    },
    Fragment {
        text: "int @0(int *p, int n) {\n  try {\n    if (n < 0) throw std::runtime_error(\"negative\");\n    return p[n] << #;\n  } catch (const std::exception &e) {\n    return -#;\n  } catch (...) {\n    throw;\n  }\n}\n",
        defines: &[0],
    },
    Fragment {
        text: "enum class @0 : unsigned { a, b = #, c };\nusing @1 = std::unique_ptr<int[]>;\ntypedef int (*@2)(int);\n",
        defines: &[],
    },
    Fragment {
        text: "extern \"C\" {\nint @0(void);\n}\nstatic_assert(sizeof(int) > 0, \"int\");\n",
        defines: &[],
    },
    Fragment {
        text: "template <typename... Ts>\nauto @0(Ts... ts) {\n  return (ts + ... + 0);\n}\n",
        defines: &[0],
    },
    Fragment {
        text: "class @0 {\n  int v_ = 0;\npublic:\n  virtual ~@0();\n  virtual void run() = 0;\n  int @1() const noexcept { return v_; }\n};\n",
        defines: &[0, 1],
    },
    Fragment {
        text: "double @0(double x) {\n  const char *s = R\"(raw \" string)\";\n  auto d = 1'000.5;\n  switch (static_cast<int>(x)) {\n  case 1: return d;\n  default: break;\n  }\n  return x * 2.0 + (s != nullptr);\n}\n",
        defines: &[0],
    },
    Fragment {
        text: "struct @0 {\n  std::size_t operator()(int *p) const { return reinterpret_cast<std::size_t>(p); }\n};\nint @1() { int *q = new int[#]; delete[] q; return 0; }\n",
        defines: &[0, 0, 1],
    },
    Fragment {
        text: "template <typename T>\nT @0(T a, T b) {\n  std::vector<std::pair<T, int>> v{{a, #}, {b, #}};\n  return v.size() > # ? a : b;\n}\n",
        defines: &[0],
    },
];

/// A generated program: a sequence of fragments.
#[derive(Clone, Debug)]
pub(crate) struct Program {
    fragments: Vec<usize>,
}

impl Program {
    pub(crate) fn random(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let count = 1 + rng.index(8);
        Self { fragments: (0..count).map(|_| rng.index(FRAGMENTS.len())).collect() }
    }

    /// The text of the program, with names, numbers and layout chosen by `seed`.
    pub(crate) fn render(&self, seed: u64) -> String {
        self.render_with_definitions(seed).0
    }

    /// The text and the names of what it defines with a body, once per definition.
    pub(crate) fn render_with_definitions(&self, seed: u64) -> (String, Vec<String>) {
        let mut rng = Rng::new(seed ^ 0x9e37_79b9_7f4a_7c15);
        let mut out = String::from(
            "#include <concepts>\n#include <cstddef>\n#include <map>\n#include <memory>\n#include <stdexcept>\n#include <string>\n#include <vector>\n",
        );
        let mut defined = Vec::new();
        let mut counter = 0usize;
        for &index in &self.fragments {
            let fragment = &FRAGMENTS[index];
            let names: Vec<String> = (0..10)
                .map(|_| {
                    counter += 1;
                    format!("n{counter}")
                })
                .collect();
            defined.extend(fragment.defines.iter().map(|&digit| names[usize::from(digit)].clone()));
            let mut chars = fragment.text.chars().peekable();
            while let Some(ch) = chars.next() {
                match ch {
                    '@' => {
                        let digit = chars.next().and_then(|d| d.to_digit(10)).unwrap_or(0);
                        out.push_str(&names[digit as usize]);
                    }
                    '#' => out.push_str(&(1 + rng.below(9)).to_string()),
                    ' ' if rng.chance(1, 16) => out.push_str("  "),
                    '\n' if rng.chance(1, 8) => out.push_str("\n// note\n"),
                    _ => out.push(ch),
                }
            }
        }
        (out, defined)
    }
}
