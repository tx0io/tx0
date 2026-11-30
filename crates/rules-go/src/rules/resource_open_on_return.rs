use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{BodyFlags, Callee, Inst, Pooled, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::Lowering;
use crate::paths::{CellStores, Effect, calls, calls_static, open_returns, tests_error};

/// ```go
/// f, err := os.Open(path)
/// if err != nil {
///     return err
/// }
/// if err := check(path); err != nil {
///     return err // f stays open
/// }
/// defer f.Close()
/// ```
/// The function closes the file on its main path, but a `return` before the `Close`, or
/// before the `defer` that closes it, leaves the file open. Each such path leaks a file
/// descriptor until the garbage collector finds the file, which a busy program may not
/// wait for. Deferring the `Close` right after the error check covers every path.
///
/// The rule follows each function through the shared IR from a call of `os.Open`,
/// `os.Create`, `os.OpenFile`, `os.CreateTemp`, `net.Dial`, `net.DialTimeout` or
/// `net.Listen`, after the branches that check its error or compare it with nil, to every `return`. A path ends at
/// a call of `Close` on the value, a `defer` of one, or wherever the value is passed to a
/// function, stored, captured, returned or assigned to another variable, since the code
/// there may close it. Only functions that call or defer `Close` on the value somewhere
/// are checked: a value never closed is the subject of `file-not-closed`. Functions with
/// constructs the lowering does not understand are skipped.
pub(crate) struct ResourceOpenOnReturn(RuleInfo);

impl ResourceOpenOnReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "resource-open-on-return",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "a file or connection that the function closes elsewhere is left open on a path to a `return`",
        ))
    }
}

impl Default for ResourceOpenOnReturn {
    fn default() -> Self {
        Self::new()
    }
}

const ACQUIRE: [&str; 7] =
    ["os.Open", "os.Create", "os.OpenFile", "os.CreateTemp", "net.Dial", "net.DialTimeout", "net.Listen"];

/// Functions that are given a file or connection and are known to leave it open.
const KEEP_OPEN: [&str; 12] = [
    "io.Copy",
    "io.CopyN",
    "io.CopyBuffer",
    "io.ReadAll",
    "io.ReadFull",
    "io.WriteString",
    "bufio.NewReader",
    "bufio.NewScanner",
    "bufio.NewWriter",
    "fmt.Fprintf",
    "fmt.Fprintln",
    "fmt.Fprint",
];

impl Rule for ResourceOpenOnReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lowered = Lowering::all(cx);
        let mut found: Vec<(tx0_ir::Span, String)> = Vec::new();
        for lowered in lowered.iter().flat_map(|f| f.iter()) {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            let stores = CellStores::of(body);
            for (block, start, call) in calls(body) {
                let ([value, err] | [value, err, ..]) = body.list(call.dsts) else { continue };
                if !calls_static(body, call, &ACQUIRE) {
                    continue;
                }
                let (value, err) = (*value, *err);
                let closes = |inst: &Inst<Pooled>| closes(body, inst, value);
                let closed_somewhere = body.insts.iter().any(closes)
                    || body.blocks.iter().any(|b| {
                        matches!(&b.term, tx0_ir::Terminator::Call { call, .. } if closes(&Inst::Call(call.clone())))
                    });
                if !closed_somewhere {
                    continue;
                }
                let effect = |inst: &Inst<Pooled>| {
                    if closes(inst) || escapes(body, inst, value) { Effect::Ends } else { Effect::Keeps }
                };
                let failed = |cond: ValueId| {
                    tests_error(body, &stores, cond, err)
                        .or_else(|| tests_error(body, &stores, cond, value).map(|non_nil| !non_nil))
                };
                let name = body.value(value).name.map_or_else(String::new, |s| body.symbol(s).to_owned());
                for at in open_returns(body, block, start, &[value], &effect, &failed) {
                    found.push((at, name.clone()));
                }
            }
        }
        found.sort();
        found.dedup();
        let root = cx.tree().root();
        for (at, name) in found {
            let symbol = crate::symbol(crate::syntax::covering_offset(root, at.start));
            let shown = if name.is_empty() { "the file".to_owned() } else { format!("`{name}`") };
            cx.report_span(
                Span::new(at.start, at.end),
                symbol,
                format!("{shown} is still open when the function returns here"),
            )
            .note("close it on this path too, or defer the `Close` right after the error check")
            .emit();
        }
    }
}

/// Whether an instruction closes the value: a call of its method `Close`, or a deferred
/// one.
fn closes(body: &tx0_ir::Body, inst: &Inst<Pooled>, value: ValueId) -> bool {
    match inst {
        Inst::Call(call) => {
            matches!(call.callee, Callee::Virtual { receiver, selector } if receiver == value && body.symbol(selector) == "Close")
        }
        Inst::Intrinsic { name, args, .. } => {
            body.symbol(*name) == "go.method.Close" && body.list(*args).first() == Some(&value)
        }
        _ => false,
    }
}

/// Whether an instruction hands the value to code that may close it.
fn escapes(body: &tx0_ir::Body, inst: &Inst<Pooled>, value: ValueId) -> bool {
    match inst {
        Inst::Call(call) => {
            let known = matches!(call.callee, Callee::Static(sym) if KEEP_OPEN.contains(&body.symbol(sym)));
            !known && (body.list(call.args).contains(&value) || call.callee == Callee::Value(value))
        }
        Inst::Store { value: stored, .. } => *stored == value,
        Inst::MakeClosure { captures, .. } => body.list(*captures).contains(&value),
        Inst::Intrinsic { name, args, .. } => {
            let name = body.symbol(*name);
            !name.starts_with("go.method.") && body.list(*args).contains(&value)
        }
        Inst::Op { op: tx0_ir::OpKind::Convert(_) | tx0_ir::OpKind::Opaque(_), args, .. } => {
            body.list(*args).contains(&value)
        }
        _ => false,
    }
}
