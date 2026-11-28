mod common;

use common::example;

#[test]
fn log_template_arguments() {
    example(
        "log-template-arguments",
        r#"
using System;
using Microsoft.Extensions.Logging;

class Orders
{
    private readonly ILogger logger;

    void Place(int id, string customer, Exception error)
    {
        logger.LogInformation("Order {Id} for {Customer}", id); // want "the message template has 2 placeholders but 1 arguments are passed"
        logger.LogError(error, "Order {Id} failed", id);
        logger.LogWarning("Retrying {Id}", id, customer); // want "the message template has 1 placeholders but 2 arguments are passed"
        logger.LogDebug("No placeholders");
    }
}
"#,
    );
}
