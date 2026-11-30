mod common;

use common::{example, example_where_comments_matter};

#[test]
fn second_service_provider() {
    example(
        "second-service-provider",
        r#"
using Microsoft.Extensions.DependencyInjection;

class Startup
{
    void ConfigureServices(IServiceCollection services)
    {
        var provider = services.BuildServiceProvider(); // want "a second service container is built during registration"
        services.AddSingleton(provider.GetRequiredService<Clock>());
    }
}

class Clock
{
}
"#,
    );
}
#[test]
fn singleton_db_context() {
    example(
        "singleton-db-context",
        r#"
using Microsoft.Extensions.DependencyInjection;

class Startup
{
    void ConfigureServices(IServiceCollection services)
    {
        services.AddSingleton<ShopDbContext>(); // want "`ShopDbContext` is registered as a singleton"
        services.AddSingleton<Clock>();
    }
}

class ShopDbContext
{
}

class Clock
{
}
"#,
    );
}
#[test]
fn body_on_get_action() {
    example(
        "body-on-get-action",
        r#"
using Microsoft.AspNetCore.Mvc;

class SearchController : ControllerBase
{
    [HttpGet]
    public IActionResult Find([FromBody] string query) => Ok(); // want "the GET action reads `query` from the body"

    [HttpPost]
    public IActionResult Save([FromBody] string item) => Ok();
}
"#,
    );
}
#[test]
fn header_added_twice_throws() {
    example(
        "header-added-twice-throws",
        r#"
using Microsoft.AspNetCore.Http;

class Caching
{
    void Set(HttpContext context)
    {
        context.Response.Headers.Add("Cache-Control", "no-store"); // want "`Headers.Add` throws if the header is already set"
        context.Response.Headers["Pragma"] = "no-cache";
    }
}
"#,
    );
}
#[test]
fn save_changes_in_async() {
    example(
        "save-changes-in-async",
        r#"
using System.Threading.Tasks;

class Orders
{
    private readonly Db db = new Db();

    async Task Add()
    {
        await Task.Yield();
        db.SaveChanges(); // want "`SaveChanges` blocks inside an `async` method"
        await db.SaveChangesAsync();
    }
}

class Db
{
    public int SaveChanges() => 0;

    public Task<int> SaveChangesAsync() => Task.FromResult(0);
}
"#,
    );
}
#[test]
fn save_changes_in_loop() {
    example(
        "save-changes-in-loop",
        r#"
using System.Collections.Generic;

class Import
{
    void Run(Db db, List<int> ids)
    {
        foreach (var id in ids)
        {
            db.Add(id);
            db.SaveChanges(); // want "`SaveChanges` runs once per loop round"
        }
        db.SaveChanges();
    }
}

class Db
{
    public void Add(int id) { }

    public int SaveChanges() => 0;
}
"#,
    );
}
#[test]
fn filter_after_materializing() {
    example(
        "filter-after-materializing",
        r#"
using System.Linq;

class Reports
{
    int Count(IQueryable<int> orders) => orders.ToList().Where(o => o > 10).Count(); // want "`Where` runs after `ToList`, in memory"

    int Better(IQueryable<int> orders) => orders.Where(o => o > 10).Count();
}
"#,
    );
}
#[test]
fn include_by_string() {
    example(
        "include-by-string",
        r#"
using System.Linq;
using Microsoft.EntityFrameworkCore;

class Orders
{
    object Load(IQueryable<Order> orders) => orders.Include("Lines").ToList(); // want "the navigation is named in a string"
}

class Order
{
}
"#,
    );
}
#[test]
fn component_parameter_not_public() {
    example(
        "component-parameter-not-public",
        r#"
using Microsoft.AspNetCore.Components;

class Counter : ComponentBase
{
    [Parameter]
    private int Start { get; set; } // want "the parameter `Start` is not public"

    [Parameter]
    public int Step { get; set; }
}
"#,
    );
}
#[test]
fn component_parameter_with_logic() {
    example(
        "component-parameter-with-logic",
        r#"
using Microsoft.AspNetCore.Components;

class Counter : ComponentBase
{
    private int start;

    [Parameter]
    public int Start // want "the parameter `Start` has code in its accessors"
    {
        get => start;
        set { start = value; Reset(); }
    }

    [Parameter]
    public int Step { get; set; }

    void Reset() { }
}
"#,
    );
}
#[test]
fn several_unmatched_value_parameters() {
    example(
        "several-unmatched-value-parameters",
        r#"
using System.Collections.Generic;
using Microsoft.AspNetCore.Components;

class Field : ComponentBase
{
    [Parameter(CaptureUnmatchedValues = true)]
    public Dictionary<string, object> Attributes { get; set; }

    [Parameter(CaptureUnmatchedValues = true)]
    public Dictionary<string, object> More { get; set; } // want "`More` is a second parameter that captures unmatched values"
}
"#,
    );
}
#[test]
fn unity_lookup_every_frame() {
    example(
        "unity-lookup-every-frame",
        r#"
using UnityEngine;

class Follow : MonoBehaviour
{
    private Transform target;

    void Start()
    {
        target = GameObject.Find("Player").transform;
    }

    void Update()
    {
        var body = GetComponent<Rigidbody>(); // want "`GetComponent` runs every frame in `Update`"
    }
}
"#,
    );
}
#[test]
fn unity_empty_message() {
    example_where_comments_matter(
        "unity-empty-message",
        r#"
using UnityEngine;

class Spinner : MonoBehaviour
{
    void Start() // want "the empty `Start` is still called by Unity"
    {
    }

    void Update()
    {
        transform.Rotate(0, 1, 0);
    }
}
"#,
    );
}
#[test]
fn unity_message_wrong_case() {
    example(
        "unity-message-wrong-case",
        r#"
using UnityEngine;

class Door : MonoBehaviour
{
    void OnTriggerenter(Collider other) // want "`OnTriggerenter` is not the Unity message `OnTriggerEnter`, so Unity never calls it"
    {
    }

    void OnTriggerExit(Collider other)
    {
    }
}
"#,
    );
}
#[test]
fn unity_tag_compared_as_string() {
    example(
        "unity-tag-compared-as-string",
        r#"
using UnityEngine;

class Pickup : MonoBehaviour
{
    void OnTriggerEnter(Collider other)
    {
        if (other.gameObject.tag == "Player") // want "the tag is compared as a string"
        {
        }
        if (other.CompareTag("Player"))
        {
        }
    }
}
"#,
    );
}
#[test]
fn unity_object_null_propagation() {
    example(
        "unity-object-null-propagation",
        r#"
using UnityEngine;

class Shooter : MonoBehaviour
{
    private Rigidbody body;

    void Fire()
    {
        body?.AddForce(Vector3.up); // want "`?.` skips Unity's check for destroyed objects"
        if (body != null)
        {
            body.AddForce(Vector3.up);
        }
    }
}
"#,
    );
}
#[test]
fn unity_object_created_with_new() {
    example(
        "unity-object-created-with-new",
        r#"
using UnityEngine;

class Health : MonoBehaviour
{
}

class Spawner : MonoBehaviour
{
    void Spawn()
    {
        var health = new Health(); // want "`Health` is a Unity object and cannot be created with `new`"
        gameObject.AddComponent<Health>();
    }
}
"#,
    );
}
#[test]
fn unity_method_by_name() {
    example(
        "unity-method-by-name",
        r#"
using UnityEngine;

class Spawner : MonoBehaviour
{
    void Start()
    {
        Invoke("Spawn", 1f); // want "`Invoke` finds its method by a string"
        Spawn();
    }

    void Spawn() { }
}
"#,
    );
}

#[test]
fn js_invokable_not_public() {
    example(
        "js-invokable-not-public",
        r#"
using System.Threading.Tasks;
using Microsoft.JSInterop;

public class Interop
{
    [JSInvokable]
    private static Task<int> Count() => Task.FromResult(1); // want "`[JSInvokable]` method `Count` is not public"

    [JSInvokable("Notify")]
    internal void Notify(string text) // want "`[JSInvokable]` method `Notify` is not public"
    {
    }

    [JSInvokable]
    public void Resize(int width)
    {
    }

    private void Helper()
    {
    }
}

public interface ICallbacks
{
    [JSInvokable]
    void Done();
}
"#,
    );
}
