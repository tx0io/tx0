using static System.Math;
using Alias = System.Collections.Generic.Dictionary<string, int>;
global using System.Linq;

var numbers = new[] { 1, 2, 3 };
int[] more = [.. numbers, 4, 5];
var (first, rest) = (numbers[0], numbers[1..]);
var last = numbers[^1];
string? name = args.Length > 0 ? args[0] : null;
var len = name?.Length ?? 0;
name ??= "nobody";
var raw = """
    He said "hi"
    """;
var interpolated = $$"""{"name": "{{name}}", "len": {{len,4:D}}}""";
var verbatim = $@"C:\{name}\{len}";
var utf8 = "bytes"u8;
Func<int, int> twice = static x => x * 2;
var add = (int a, int b) => a + b;
var typed = int (string s) => s.Length;
var tuple = (Count: 1, Name: "x");
object boxed = (object)len;
var casted = (int)Abs(-3.5);
var shifted = len >> 2 >>> 1;
len >>= 1;
var generic = Enumerable.Empty<int>().Select(i => i + 1).ToList();
var compare = len < 3 && len > 1;
var obj = new { Id = 1, name };
var created = new Alias { ["a"] = 1, ["b"] = 2 };
var record = new Point(1, 2) with { Y = 3 };
var query = from n in numbers
            let square = n * n
            where square > 2
            join m in more on n equals m into joined
            orderby n descending, square
            group n by n % 2 into g
            select new { g.Key, Count = g.Count() };
var description = record switch
{
    { X: 0, Y: 0 } => "origin",
    (var x, 0) when x > 0 => "positive x axis",
    { X: > 0 and < 10 } or { Y: not 0 } => "near",
    Point { Y: var y } p => $"y is {y} in {p}",
    _ => throw new InvalidOperationException(),
};
if (boxed is int { } value and > 0 && numbers is [1, .., var end])
{
    Console.WriteLine(value + end);
}
unsafe
{
    int* pointer = stackalloc int[4];
    delegate*<int, void> callback = null;
    pointer[0] = sizeof(int);
    var product = (pointer[0] * scale) + (width * height);
    (int* first, int second) = (pointer, 2);
}
await Task.Delay(TimeSpan.FromMilliseconds(1));
await foreach (var item in Stream()) { }
await using var resource = new Resource();

static async IAsyncEnumerable<int> Stream()
{
    yield return 1;
    await Task.Yield();
}

record Point(int X, int Y);
