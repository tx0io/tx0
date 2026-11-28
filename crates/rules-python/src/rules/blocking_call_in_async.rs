use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `time.sleep(1)` in an `async def`: a call that blocks holds up the whole event loop,
/// so every other task waits until it returns. The async counterparts, such as
/// `asyncio.sleep`, `asyncio.create_subprocess_exec` or an async HTTP client, let other
/// tasks run meanwhile; work that has to block can go to `asyncio.to_thread`.
///
/// Reported are `time.sleep`, the functions of `subprocess`, `os.system`, `os.popen`,
/// `os.wait`, the request functions of `requests` and `urllib.request.urlopen`, and
/// `input`, called directly in the body of an `async def`, not in a function nested in it.
pub(crate) struct BlockingCallInAsync(RuleInfo);

impl BlockingCallInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "blocking-call-in-async",
            Tier::Recommended,
            Level::Warning,
            &["bug", "performance"],
            "an `async` function makes a call that blocks the event loop",
        ))
    }
}

impl Default for BlockingCallInAsync {
    fn default() -> Self {
        Self::new()
    }
}

const BLOCKING: &[&str] = &[
    "time.sleep",
    "subprocess.run",
    "subprocess.call",
    "subprocess.check_call",
    "subprocess.check_output",
    "subprocess.getoutput",
    "subprocess.getstatusoutput",
    "os.system",
    "os.popen",
    "os.wait",
    "os.waitpid",
    "requests.get",
    "requests.post",
    "requests.put",
    "requests.patch",
    "requests.delete",
    "requests.head",
    "requests.request",
    "urllib.request.urlopen",
    "input",
];

impl Rule for BlockingCallInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, BLOCKING) {
            let owner = call.ancestors().find(|a| [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()));
            if !owner.is_some_and(|d| d.kind() == FUNCTION_DEF && d.child_token(ASYNC_KW).is_some()) {
                continue;
            }
            cx.report(call, format!("`{name}` blocks the event loop, and every other task waits for it"))
                .note("use the async counterpart, or `asyncio.to_thread`")
                .emit();
        }
    }
}
