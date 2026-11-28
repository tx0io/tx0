//! A `session-timeout` in `web.xml` of zero or less, which never expires, or above the
//! parameter `max`, 30 minutes by default. Stolen or forgotten sessions stay usable
//! (CWE-613).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebLongSession,
    "web-long-session",
    Strict,
    ["security", "cwe-613"],
    "a web application session lasts longer than the configured maximum",
    [("max", 30, "the longest session timeout allowed, in minutes")]
);

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let doc = Doc::of(cx);
    for (index, timeout) in doc.named("session-timeout") {
        let Ok(minutes) = doc.text(index).parse::<i64>() else { continue };
        if minutes <= 0 || minutes > max {
            at_tag(
                cx,
                &doc,
                timeout,
                format!(
                    "sessions last {} ",
                    if minutes <= 0 { "forever".to_owned() } else { format!("{minutes} minutes") }
                ),
            );
        }
    }
}
