mod common;

use common::example;

#[test]
fn new_http_client() {
    example(
        "new-http-client",
        r#"
using System.Net.Http;
using System.Threading.Tasks;

class Api
{
    private static readonly HttpClient Shared = new HttpClient();

    async Task<string> Get(string url)
    {
        using var client = new HttpClient(); // want "a new `HttpClient` is created for a single use"
        return await client.GetStringAsync(url) + await Shared.GetStringAsync(url);
    }
}
"#,
    );
}
