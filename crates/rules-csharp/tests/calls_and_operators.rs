mod common;

use common::example;

#[test]
fn same_argument_twice() {
    example(
        "same-argument-twice",
        r#"
using System;

class Limits
{
    int Clamp(int a, int b) => Math.Max(a, a); // want "`Max` is given `a` twice"

    string Clean(string s) => s.Replace("-", "-"); // want "`Replace` is given `"-"` twice"

    int Fine(int a, int b) => Math.Max(a, b);
}
"#,
    );
}
#[test]
fn event_raised_without_subscribers_check() {
    example(
        "event-raised-without-subscribers-check",
        r#"
using System;

class Button
{
    public event EventHandler Clicked;

    public void Click()
    {
        Clicked(this, EventArgs.Empty); // want "the event `Clicked` is raised directly and throws without subscribers"
    }

    public void SafeClick()
    {
        Clicked?.Invoke(this, EventArgs.Empty);
    }
}
"#,
    );
}
#[test]
fn nullable_value_unchecked() {
    example(
        "nullable-value-unchecked",
        r#"
using System;

class Orders
{
    int Total(int? count) => count.Value * 2; // want "`count.Value` is read without testing `count` for a value"

    int Safe(int? count) => count.HasValue ? count.Value : 0;
}
"#,
    );
}
#[test]
fn culture_dependent_parse() {
    example(
        "culture-dependent-parse",
        r#"
using System.Globalization;

class Settings
{
    double Ratio(string text) => double.Parse(text); // want "`double.Parse` uses the culture of the current thread"

    double Fixed(string text) => double.Parse(text, CultureInfo.InvariantCulture);
}
"#,
    );
}
#[test]
fn dispose_without_base_call() {
    example(
        "dispose-without-base-call",
        r#"
using System.IO;

class Wrapper : Stream
{
    private readonly Stream inner = new MemoryStream();

    protected override void Dispose(bool disposing) // want "this `Dispose` override does not call the base class's `Dispose`"
    {
        inner.Dispose();
    }

    public override bool CanRead => true;
    public override bool CanSeek => false;
    public override bool CanWrite => false;
    public override long Length => 0;
    public override long Position { get; set; }
    public override void Flush() { }
    public override int Read(byte[] buffer, int offset, int count) => 0;
    public override long Seek(long offset, SeekOrigin origin) => 0;
    public override void SetLength(long value) { }
    public override void Write(byte[] buffer, int offset, int count) { }
}
"#,
    );
}
#[test]
fn floating_point_equality() {
    example(
        "floating-point-equality",
        r#"
class Physics
{
    bool AtRest(double speed) => speed == 0.1; // want "`speed == 0.1` compares a floating-point value exactly"

    bool Zero(double speed) => speed == 0.0;
}
"#,
    );
}
#[test]
fn random_created_in_loop() {
    example(
        "random-created-in-loop",
        r#"
using System;

class Dice
{
    int[] Roll(int n)
    {
        var results = new int[n];
        for (int i = 0; i < n; i++)
        {
            results[i] = new Random().Next(6); // want "a new `Random` is created on every round of the loop"
        }
        return results;
    }
}
"#,
    );
}
#[test]
fn char_array_iteration() {
    example(
        "char-array-iteration",
        r#"
class Counter
{
    int Vowels(string text)
    {
        int n = 0;
        foreach (var c in text.ToCharArray()) // want "the string is copied into an array only to be iterated"
        {
            if ("aeiou".IndexOf(c) >= 0) n++;
        }
        return n;
    }
}
"#,
    );
}
#[test]
fn process_exit_in_library() {
    example(
        "process-exit-in-library",
        r#"
using System;

class Config
{
    void Load(string path)
    {
        if (path == null)
        {
            Environment.Exit(1); // want "`Environment.Exit` ends the whole process here"
        }
    }
}
"#,
    );
}
#[test]
fn format_without_placeholders() {
    example(
        "format-without-placeholders",
        r#"
class Messages
{
    string Hello() => string.Format("hello"); // want "`string.Format` has nothing to format"

    string Named(string n) => string.Format("hello {0}", n);
}
"#,
    );
}
#[test]
fn blocking_wait_all_in_async() {
    example(
        "blocking-wait-all-in-async",
        r#"
using System.Threading.Tasks;

class Batch
{
    async Task Run(Task a, Task b)
    {
        Task.WaitAll(a, b); // want "`Task.WaitAll` blocks inside an `async` method"
        await Task.WhenAll(a, b);
    }
}
"#,
    );
}
#[test]
fn recursive_equality_operator() {
    example(
        "recursive-equality-operator",
        r#"
class Money
{
    public decimal Amount;

    public static bool operator ==(Money a, Money b)
    {
        if (a == null) // want "`a == null` calls this operator again"
        {
            return b is null;
        }
        return !(b is null) && a.Amount == b.Amount;
    }

    public static bool operator !=(Money a, Money b) => !(a == b);

    public override bool Equals(object o) => o is Money m && this == m;

    public override int GetHashCode() => Amount.GetHashCode();
}
"#,
    );
}
#[test]
fn token_none_despite_parameter() {
    example(
        "token-none-despite-parameter",
        r#"
using System.Threading;
using System.Threading.Tasks;

class Sync
{
    async Task Run(CancellationToken token)
    {
        await Task.Delay(100, CancellationToken.None); // want "`CancellationToken.None` is passed although the method received a token"
        await Task.Delay(100, token);
    }
}
"#,
    );
}
#[test]
fn rooted_path_combined() {
    example(
        "rooted-path-combined",
        r#"
using System.IO;

class Logs
{
    string Dir(string root) => Path.Combine(root, "/logs"); // want "this rooted part makes `Path.Combine` drop the parts before it"

    string Fine(string root) => Path.Combine(root, "logs");
}
"#,
    );
}
#[test]
fn midpoint_rounding_default() {
    example(
        "midpoint-rounding-default",
        r#"
using System;

class Invoice
{
    decimal Total(decimal net) => Math.Round(net * 1.19m, 2); // want "`Math.Round` rounds halves to even here"

    decimal Explicit(decimal net) => Math.Round(net, 2, MidpointRounding.AwayFromZero);
}
"#,
    );
}
#[test]
fn delegate_begin_invoke() {
    example(
        "delegate-begin-invoke",
        r#"
using System;

class Worker
{
    void Start(Action work)
    {
        work.BeginInvoke(null, null); // want "`BeginInvoke` on a delegate throws on .NET Core and later"
    }
}
"#,
    );
}
