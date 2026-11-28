mod common;

use common::example;

#[test]
fn interpolated_log_message() {
    example(
        "interpolated-log-message",
        r#"
using Microsoft.Extensions.Logging;

class Shop
{
    private readonly ILogger logger;

    void Sell(int id)
    {
        logger.LogInformation($"Sold {id}"); // want "this log message is interpolated instead of a template with arguments"
        logger.LogInformation("Sold {Id}", id);
    }
}
"#,
    );
}
