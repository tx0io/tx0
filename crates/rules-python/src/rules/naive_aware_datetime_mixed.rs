use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ATTRIBUTE_EXPR, BANG_EQ, BINARY_EXPR, CALL_EXPR, COMPARE_EXPR, EQ_EQ, GT, GT_EQ, LT, LT_EQ, MINUS, NAME,
    PLUS,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::{Args, Keyword, callee, keyword_constant, sole_value};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `datetime.now() < expires_at` where `expires_at` has a time zone: Python refuses to
/// order or subtract a datetime without a time zone (naive) and one with a time zone
/// (aware), and raises `TypeError`; `==` between them is always false. The mix usually
/// comes from `datetime.now()` or `datetime.utcnow()` on one side and a value made with
/// `timezone.utc` on the other, and it fails only when that line runs.
///
/// Both sides must be known by their construction in the same file: calls of
/// `datetime.now`, `today`, `utcnow`, `fromtimestamp`, `utcfromtimestamp` and the
/// `datetime` constructor, with or without a time zone argument, `replace(tzinfo=...)`,
/// `astimezone(...)`, a `timedelta` added to or taken from one of these, and variables
/// bound once to such a value. Values of unknown origin are left alone.
pub(crate) struct NaiveAwareDatetimeMixed(RuleInfo);

impl NaiveAwareDatetimeMixed {
    pub(crate) fn new() -> Self {
        Self(info(
            "naive-aware-datetime-mixed",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a datetime without a time zone is compared with or subtracted from one that has a time zone",
        ))
    }
}

impl Default for NaiveAwareDatetimeMixed {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    Naive,
    Aware,
}

impl Rule for NaiveAwareDatetimeMixed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR, BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("datetime") {
            return;
        }
        let mut scopes = None;
        let pairs = cx.nodes_of(COMPARE_EXPR).chain(cx.nodes_of(BINARY_EXPR));
        let mut found: Vec<(SyntaxNode<'_>, &'static str)> = Vec::new();
        for node in pairs {
            let elements: Vec<Element<'_>> = node.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                let kind = op.kind();
                let what = if node.kind() == BINARY_EXPR {
                    if kind != MINUS {
                        continue;
                    }
                    "subtracting"
                } else if [LT, LT_EQ, GT, GT_EQ].contains(&kind) {
                    "ordering"
                } else if kind == EQ_EQ || kind == BANG_EQ {
                    "equality"
                } else {
                    continue;
                };
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                let (Some(left), Some(right)) = (left, right) else { continue };
                if !may_be_datetime(left) || !may_be_datetime(right) {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let (Some(a), Some(b)) = (zone(scopes, left, 0), zone(scopes, right, 0)) else { continue };
                if a != b {
                    found.push((node, what));
                    break;
                }
            }
        }
        for (node, what) in found {
            let message = match what {
                "subtracting" => {
                    "this subtracts a datetime with a time zone and one without, which raises `TypeError`"
                }
                "ordering" => {
                    "this orders a datetime with a time zone and one without, which raises `TypeError`"
                }
                _ => "a datetime with a time zone is never equal to one without",
            };
            cx.report(node, message)
                .note("give both values a time zone, as with `datetime.now(timezone.utc)`")
                .emit();
        }
    }
}

/// A cheap test that an operand may be a datetime of a known kind: a call or a name.
fn may_be_datetime(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    [CALL_EXPR, NAME, BINARY_EXPR].contains(&node.kind())
}

/// Whether an expression is a datetime without or with a time zone, as far as its
/// construction tells.
fn zone(scopes: &Scopes<'_>, node: SyntaxNode<'_>, depth: u8) -> Option<Zone> {
    if depth > 3 {
        return None;
    }
    let node = unparen(node);
    match node.kind() {
        k if k == NAME => zone(scopes, sole_value(scopes, node)?, depth + 1),
        k if k == BINARY_EXPR => {
            if node.child_token(PLUS).is_none() && node.child_token(MINUS).is_none() {
                return None;
            }
            let mut parts = node.children();
            let (left, right) = (parts.next()?, parts.next()?);
            if is_timedelta(scopes, right) {
                zone(scopes, left, depth + 1)
            } else if node.child_token(PLUS).is_some() && is_timedelta(scopes, left) {
                zone(scopes, right, depth + 1)
            } else {
                None
            }
        }
        k if k == CALL_EXPR => call_zone(scopes, node, depth),
        _ => None,
    }
}

fn is_timedelta(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == CALL_EXPR && callee(scopes, node).is_some_and(|q| q == "datetime.timedelta")
}

/// Whether an argument gives a time zone: present and not `None`.
fn gives_zone(arg: Option<SyntaxNode<'_>>) -> Zone {
    match arg {
        Some(a) if keyword_constant(a) != Some(Keyword::None) => Zone::Aware,
        _ => Zone::Naive,
    }
}

fn call_zone(scopes: &Scopes<'_>, call: SyntaxNode<'_>, depth: u8) -> Option<Zone> {
    let args = Args::of(call)?;
    if args.unpacked {
        return None;
    }
    let target = unparen(call.first_child()?);
    // Methods that set the zone of any datetime.
    if target.kind() == ATTRIBUTE_EXPR {
        let method = target.last_token()?.text();
        if method == b"astimezone" && !args.positional.is_empty() {
            return receiver_is_datetime(scopes, target, depth).then_some(Zone::Aware);
        }
        if method == b"replace" {
            let tz = args.keyword("tzinfo")?;
            if !receiver_is_datetime(scopes, target, depth) {
                return None;
            }
            return Some(gives_zone(Some(tz)));
        }
    }
    let name = callee(scopes, call)?;
    let name = name.strip_prefix("datetime.")?;
    match name {
        "datetime.utcnow" | "datetime.today" => args.positional.is_empty().then_some(Zone::Naive),
        "datetime.now" => Some(gives_zone(args.get(0, "tz"))),
        "datetime.utcfromtimestamp" => Some(Zone::Naive),
        "datetime.fromtimestamp" => (!args.positional.is_empty()).then(|| gives_zone(args.get(1, "tz"))),
        "datetime" => {
            // year, month and day are required; tzinfo is the eighth.
            if args.positional.len() + args.keywords.len() < 3 {
                return None;
            }
            Some(gives_zone(args.get(7, "tzinfo")))
        }
        _ => None,
    }
}

/// Whether the receiver of a method is itself a datetime of known kind, so that
/// `replace` and `astimezone` are those of `datetime`.
fn receiver_is_datetime(scopes: &Scopes<'_>, attribute: SyntaxNode<'_>, depth: u8) -> bool {
    attribute.first_child().is_some_and(|r| zone(scopes, r, depth + 1).is_some())
}
