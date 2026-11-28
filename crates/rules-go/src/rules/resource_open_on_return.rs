use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_ir::{BodyFlags, Callee, Inst, ValueId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::lower::Lowered;
use crate::paths::{
    Use, calls, calls_static, effect_of, open_returns, passed, released_somewhere, tests_error,
};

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
/// there may close it. A function of the same file that is given the value is looked
/// into, a few calls deep: when it neither closes its parameter nor hands it on, the path
/// goes on past the call; functions of the standard library known to leave a reader or
/// writer open, such as `io.Copy` or `json.NewDecoder`, do the same. Only functions that call or defer `Close` on the value somewhere
/// are checked, themselves or through such a function: a value never closed is the subject of `file-not-closed`. Functions with
/// constructs the lowering does not understand are skipped.
pub(crate) struct ResourceOpenOnReturn(RuleInfo);

impl ResourceOpenOnReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "resource-open-on-return",
            Tier::Default,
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
const KEEP_OPEN: [&str; 40] = [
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
    "io.LimitReader",
    "io.TeeReader",
    "io.MultiReader",
    "io.MultiWriter",
    "io.NewSectionReader",
    "bufio.NewReaderSize",
    "bufio.NewWriterSize",
    "encoding/json.NewDecoder",
    "encoding/json.NewEncoder",
    "encoding/xml.NewDecoder",
    "encoding/xml.NewEncoder",
    "encoding/csv.NewReader",
    "encoding/csv.NewWriter",
    "encoding/gob.NewDecoder",
    "encoding/gob.NewEncoder",
    "encoding/base64.NewDecoder",
    "encoding/base64.NewEncoder",
    "encoding/hex.NewDecoder",
    "encoding/hex.NewEncoder",
    "compress/gzip.NewReader",
    "compress/gzip.NewWriter",
    "compress/zlib.NewReader",
    "compress/zlib.NewWriter",
    "archive/tar.NewReader",
    "archive/tar.NewWriter",
    "archive/zip.NewWriter",
    "fmt.Fscan",
    "fmt.Fscanf",
];

impl Rule for ResourceOpenOnReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let file = Lowered::of(cx);
        let mut found: Vec<(tx0_ir::Span, String)> = Vec::new();
        for lowered in &file.bodies {
            let body = &lowered.body;
            if body.flags.contains(BodyFlags::OPAQUE) {
                continue;
            }
            for (block, start, call) in calls(body) {
                let ([value, err] | [value, err, ..]) = call.dsts.as_slice() else { continue };
                if !calls_static(body, call, &ACQUIRE) {
                    continue;
                }
                let (value, err) = (*value, *err);
                if !released_somewhere(&file, body, value, &judge) {
                    continue;
                }
                let effect = |inst: &Inst| effect_of(&file, body, inst, value, &judge);
                let failed = |cond: ValueId| {
                    tests_error(body, cond, err)
                        .or_else(|| tests_error(body, cond, value).map(|non_nil| !non_nil))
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
fn closes(body: &tx0_ir::Body, inst: &Inst, value: ValueId) -> bool {
    match inst {
        Inst::Call(call) => {
            matches!(call.callee, Callee::Virtual { receiver, selector } if receiver == value && body.symbol(selector) == "Close")
        }
        Inst::Intrinsic { name, args, .. } => {
            body.symbol(*name) == "go.method.Close" && args.first() == Some(&value)
        }
        _ => false,
    }
}

/// What an instruction does with the value: closes it, hands it to code that may close
/// it, or passes it to a function of this file whose summary decides.
fn judge(body: &tx0_ir::Body, inst: &Inst, value: ValueId) -> Use {
    if closes(body, inst, value) {
        return Use::Releases;
    }
    let escapes = match inst {
        Inst::Call(call) => {
            if matches!(call.callee, Callee::Static(sym) if KEEP_OPEN.contains(&body.symbol(sym))) {
                return Use::None;
            }
            if let Some((callee, at)) = passed(body, call, value) {
                return Use::Passes(callee, at);
            }
            call.args.contains(&value) || call.callee == Callee::Value(value)
        }
        Inst::Store { value: stored, .. } => *stored == value,
        Inst::MakeClosure { captures, .. } => captures.contains(&value),
        Inst::Intrinsic { name, args, .. } => {
            let name = body.symbol(*name);
            !name.starts_with("go.method.") && args.contains(&value)
        }
        Inst::Op { op: tx0_ir::OpKind::Convert(_) | tx0_ir::OpKind::Opaque(_), args, .. } => {
            args.contains(&value)
        }
        _ => false,
    };
    if escapes { Use::Escapes } else { Use::None }
}
