use tx0_rule::Context;

use super::report_input;
use crate::syntax::calls;

rule! {
    /// `mail($to, $subject, $body, "From: " . $_POST['email'])`: headers taken from the
    /// request can carry line breaks that add `Bcc:` lines and turn the form into a spam
    /// relay, and the fifth argument passes options to the mail program, such as a file to
    /// log to. Validate addresses with `filter_var` and keep the extra parameters fixed.
    MailHeaderFromRequest,
    "mail-header-from-request",
    Default,
    Error,
    ["security", "cwe-93"],
    "mail headers or sendmail options are built from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("mail(") {
        return;
    }
    let sinks: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "mail" | "mb_send_mail"))
        .flat_map(|c| [c.arg(3), c.arg(4)].into_iter().flatten().map(move |a| (c.node, a)))
        .collect();
    for (call, arg) in sinks {
        report_input(
            cx,
            call,
            arg,
            "the mail headers",
            "validate addresses with `filter_var` and remove line breaks",
        );
    }
}
