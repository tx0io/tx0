//! The analysis as a [`Domain`] of the interprocedural scheduler, so that it runs over a
//! project's call graph bottom-up and incrementally once `tx0-interproc` solves graphs.

use tx0_interproc::{CalleeSummaries, Domain};
use tx0_ir::{Body, Call, FuncKey, Pooled};
use tx0_summary::{Component, Summary};

use crate::{CallInfo, Callees, Lang, Source, analyze, callee_name};

/// Null dereferences across calls as a domain: the output is the summary of a function.
/// Calls the call graph does not resolve go to `models`, which maps a call of a body to
/// what a library model says of it.
pub struct NullDomain<M> {
    pub lang: Lang,
    pub models: M,
}

impl<M> std::fmt::Debug for NullDomain<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NullDomain").field("lang", &self.lang).finish_non_exhaustive()
    }
}

struct Scheduled<'a, M> {
    callees: &'a dyn CalleeSummaries<Summary>,
    models: &'a M,
}

impl<M: Fn(&Body, &Call<Pooled>) -> Option<CallInfo>> Callees for Scheduled<'_, M> {
    fn call(&self, body: &Body, call: &Call<Pooled>) -> Option<CallInfo> {
        let keys = self.callees.targets(call.site).map(tx0_interproc::Targets::keys).unwrap_or_default();
        if keys.is_empty() {
            return (self.models)(body, call);
        }
        let name = callee_name(body, call).unwrap_or_default();
        let mut infos = Vec::with_capacity(keys.len());
        for key in keys {
            let summary = self.callees.summary(key, Component::Nullness)?;
            infos.push(CallInfo::from_summary(summary, Source::Project, name.clone()));
        }
        CallInfo::join(infos)
    }
}

impl<M: Fn(&Body, &Call<Pooled>) -> Option<CallInfo> + Sync> Domain for NullDomain<M> {
    type Out = Summary;

    fn analyze(&self, body: &Body, callees: &dyn CalleeSummaries<Summary>) -> Summary {
        analyze(body, &self.lang, &Scheduled { callees, models: &self.models }).summary
    }

    fn initial(&self, _: &FuncKey) -> Summary {
        Summary::unknown()
    }

    fn widen(&self, _: &FuncKey, previous: &Summary, next: Summary) -> Summary {
        if *previous == next { next } else { Summary::unknown() }
    }

    fn top(&self, _: &FuncKey) -> Summary {
        Summary::unknown()
    }
}
