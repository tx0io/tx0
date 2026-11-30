use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// Android runs the callbacks of activities, fragments, services, receivers and views on
/// the main thread, which also draws the screen and handles input. `runBlocking` there
/// stops the whole interface until the coroutine ends; after a few seconds the system
/// reports the app as not responding. The same holds for functions marked `@MainThread`,
/// `@UiThread` or `@Composable`.
///
/// Reported for `runBlocking` directly in such a function, or in lambdas that run in place
/// such as `let` or `apply`, where the function is a known main-thread callback such as
/// `onCreate`, `onViewCreated` or `onReceive` of such a class. A lambda handed to another
/// thread or a later callback, other callbacks, which may run on a worker thread as
/// `onHandleIntent` does, and previews (`@Preview`) are left alone. Files that import
/// nothing from Android are left alone.
pub(crate) struct RunBlockingOnMain(RuleInfo);

impl RunBlockingOnMain {
    pub(crate) fn new() -> Self {
        Self(info(
            "run-blocking-on-main-thread",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android", "async"],
            "`runBlocking` is called on the Android main thread, which freezes the interface while it waits",
        ))
    }
}

impl Default for RunBlockingOnMain {
    fn default() -> Self {
        Self::new()
    }
}

/// Supertypes, by the end of their name, whose lifecycle callbacks run on the main thread.
const MAIN_THREAD_TYPES: &[&str] = &[
    "Activity",
    "Fragment",
    "Service",
    "Receiver",
    "Application",
    "View",
    "Layout",
    "Adapter",
    "Dialog",
    "ViewModel",
];

/// Callbacks of such types that the platform runs on the main thread. A class can also
/// implement interfaces of its own with callbacks named `on...`, which may run anywhere.
const MAIN_CALLBACKS: &[&str] = &[
    "onCreate",
    "onStart",
    "onRestart",
    "onResume",
    "onPostCreate",
    "onPostResume",
    "onPause",
    "onStop",
    "onDestroy",
    "onNewIntent",
    "onActivityResult",
    "onRequestPermissionsResult",
    "onSaveInstanceState",
    "onRestoreInstanceState",
    "onConfigurationChanged",
    "onWindowFocusChanged",
    "onBackPressed",
    "onCreateOptionsMenu",
    "onPrepareOptionsMenu",
    "onOptionsItemSelected",
    "onKeyDown",
    "onKeyUp",
    "onAttach",
    "onDetach",
    "onCreateView",
    "onViewCreated",
    "onActivityCreated",
    "onViewStateRestored",
    "onDestroyView",
    "onCreateDialog",
    "onDismiss",
    "onCancel",
    "onReceive",
    "onStartCommand",
    "onBind",
    "onUnbind",
    "onRebind",
    "onTaskRemoved",
    "onLowMemory",
    "onTrimMemory",
    "onCleared",
    "onTileAdded",
    "onTileRemoved",
    "onStartListening",
    "onStopListening",
    "onClick",
    "onLongClick",
    "onTouchEvent",
    "onDraw",
    "onMeasure",
    "onLayout",
    "onSizeChanged",
    "onAttachedToWindow",
    "onDetachedFromWindow",
    "onBindViewHolder",
    "onCreateViewHolder",
    "onViewRecycled",
    "onStartJob",
    "onStopJob",
];

impl Rule for RunBlockingOnMain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("runBlocking") {
            return;
        }
        let imports = Imports::of(cx);
        if !imports.uses_package("android") && !imports.uses_package("androidx") {
            return;
        }
        for call in calls_named(cx, &["runBlocking"]) {
            if call.callee.kind() != NAME_REF {
                continue;
            }
            let Some(function) = function_running(call.node) else { continue };
            let Some(why) = main_thread(function) else { continue };
            cx.report(call.callee, format!("`runBlocking` in {why} blocks the main thread"))
                .note(
                    "launch a coroutine in a lifecycle scope, or move the blocking work off the main thread",
                )
                .emit();
        }
    }
}

/// The function whose body runs the node in place: through blocks and lambdas of calls
/// such as `let`, but not through lambdas that may run elsewhere or later.
fn function_running(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut at = node;
    loop {
        let body = at.ancestors().find(|a| {
            matches!(
                a.kind(),
                FUN_DECL
                    | ANON_FUN
                    | LAMBDA_EXPR
                    | PROPERTY_ACCESSOR
                    | SECONDARY_CONSTRUCTOR
                    | INIT_BLOCK
                    | CLASS_BODY
            )
        })?;
        match body.kind() {
            FUN_DECL => return Some(body),
            LAMBDA_EXPR => {
                let call = call_of_lambda(body)?;
                if !call.name().is_some_and(|n| INLINE_SCOPES.contains(&n)) {
                    return None;
                }
                at = call.node;
            }
            _ => return None,
        }
    }
}

/// Why a function runs on the main thread, if it is plain that it does.
fn main_thread(function: SyntaxNode<'_>) -> Option<String> {
    if has_modifier(function, SUSPEND_KW) {
        return None;
    }
    let marks = annotations(function);
    if marks.iter().any(|a| matches!(*a, "WorkerThread" | "AnyThread" | "BinderThread" | "Preview")) {
        return None;
    }
    if let Some(mark) = marks.iter().find(|a| matches!(**a, "MainThread" | "UiThread" | "Composable")) {
        return Some(format!("a `@{mark}` function"));
    }
    let name = name_of(function)?;
    let callback = has_modifier(function, OVERRIDE_KW) && MAIN_CALLBACKS.contains(&name);
    if !callback {
        return None;
    }
    let class = enclosing_class(function).filter(|c| c.kind() == CLASS_DECL)?;
    let list = class.child(SUPERTYPE_LIST)?;
    let supertype =
        list.children().filter_map(|s| s.descendants().find(|d| d.kind() == USER_TYPE)).find_map(|t| {
            let name = type_name(t)?;
            MAIN_THREAD_TYPES.iter().any(|m| name.ends_with(m)).then_some(name)
        })?;
    Some(format!("`{name}` of a `{supertype}`"))
}
