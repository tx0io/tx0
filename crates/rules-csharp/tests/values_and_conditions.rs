mod common;
mod fixes;

use common::{example, example_where_comments_matter};
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn reference_equals_value_type() {
    example(
        "reference-equals-value-type",
        r#"
using System;

class Ids
{
    bool Same(int a, int b) => ReferenceEquals(a, b); // want "`ReferenceEquals` is given a `int`, which is boxed and never the same reference"

    bool Same(object a, object b) => object.ReferenceEquals(a, b);

    bool Now(DateTime when) => object.ReferenceEquals(when, null); // want "`ReferenceEquals` is given a `DateTime`, which is boxed and never the same reference"
}
"#,
    );
}
#[test]
fn bool_assigned_in_condition() {
    example(
        "bool-assigned-in-condition",
        r#"
class Flags
{
    bool done;

    void Run(bool ready, bool other)
    {
        if (done = true) // want "`done = true` assigns in a condition"
        {
        }
        while (ready = false) // want "`ready = false` assigns in a condition"
        {
        }
        if (ready = other)
        {
        }
        if (done == true)
        {
        }
    }
}
"#,
    );
}
#[test]
fn odd_test_with_one() {
    example(
        "odd-test-with-one",
        r#"
class Parity
{
    bool Odd(int n) => n % 2 == 1; // want "`n % 2 == 1` misses negative odd numbers"

    bool Odd(uint n) => n % 2 == 1;

    bool Even(int n) => n % 2 == 0;
}
"#,
    );
}
#[test]
fn unsigned_sign_test() {
    example(
        "unsigned-sign-test",
        r#"
class Sizes
{
    bool Bad(uint size) => size < 0; // want "`size < 0` is always false, as the `uint` is never negative"

    bool Fine(int size) => size < 0;

    void Check(ulong n)
    {
        if (n >= 0) // want "`n >= 0` is always true, as the `ulong` is never negative"
        {
        }
    }
}
"#,
    );
}
#[test]
fn int_product_widened() {
    example(
        "int-product-widened",
        r#"
class Sizes
{
    long Bytes(int count, int size)
    {
        long total = count * size; // want "`count * size` is computed in `int` and may overflow before it is widened"
        long wide = (long)count * size;
        long small = 4 * 1024;
        total = count * 1024; // want "`count * 1024` is computed in `int` and may overflow before it is widened"
        return total + wide + small;
    }
}
"#,
    );
}
#[test]
fn abs_of_hash_code() {
    example(
        "abs-of-hash-code",
        r#"
using System;

class Buckets
{
    int Index(object key, int n) => Math.Abs(key.GetHashCode()) % n; // want "`Math.Abs` of a hash code throws when the hash is `int.MinValue`"

    int Masked(object key, int n) => (key.GetHashCode() & int.MaxValue) % n;
}
"#,
    );
}
#[test]
fn rounded_integer_division() {
    example(
        "rounded-integer-division",
        r#"
using System;

class Pages
{
    int Count(int items, int size) => (int)Math.Ceiling(items / size); // want "`items / size` divides integers, so `Math.Ceiling` has no fraction left to round"

    int Fine(int items, int size) => (int)Math.Ceiling(items / (double)size);

    double Half(long total) => Math.Round(total / 2); // want "`total / 2` divides integers, so `Math.Round` has no fraction left to round"
}
"#,
    );
}
#[test]
fn impossible_mask_test() {
    example(
        "impossible-mask-test",
        r#"
class Bits
{
    bool Wrong(int flags) => (flags & 4) == 2; // want "`(flags & 4) == 2` is always false: the mask cannot give that value"

    bool Right(int flags) => (flags & 4) == 4;

    bool Or(int flags) => (flags | 1) != 4; // want "`(flags | 1) != 4` is always true: the mask cannot give that value"

    bool Zero(int flags) => (flags & 0x30) == 0x10;
}
"#,
    );
}
#[test]
fn impossible_range() {
    example(
        "impossible-range",
        r#"
class Ranges
{
    bool Never(int x) => x > 10 && x < 5; // want "`x > 10 && x < 5` is always false"

    bool Always(int x) => x < 5 || x > 3; // want "`x < 5 || x > 3` is always true"

    bool Inside(int x) => x > 0 && x < 10;

    bool Outside(int x) => x < 0 || x > 10;

    bool Both(int x) => x == 1 && x == 2; // want "`x == 1 && x == 2` is always false"

    bool Either(int x) => x != 1 || x != 2; // want "`x != 1 || x != 2` is always true"

    bool Edge(int x) => x >= 5 && x <= 5;
}
"#,
    );
}
#[test]
fn bool_literal_operand() {
    example(
        "bool-literal-operand",
        r#"
class Toggles
{
    bool A(bool x) => x && true; // want "the literal in `x && true` does nothing"

    bool B(bool x) => false || x; // want "the literal in `false || x` does nothing"

    bool C(bool x) => x && false; // want "the literal in `x && false` fixes the result"

    bool D(bool x, bool y) => x && y;
}
"#,
    );
}
#[test]
fn constant_condition() {
    example(
        "constant-condition",
        r#"
class Debugging
{
    void Run()
    {
        if (false) // want "`if` tests the constant `false`"
        {
            Trace();
        }
        while (true)
        {
            break;
        }
        while (false) // want "`while` tests the constant `false`"
        {
        }
    }

    void Trace() { }
}
"#,
    );
}
#[test]
fn index_of_above_zero() {
    example(
        "index-of-above-zero",
        r#"
class Paths
{
    bool HasDot(string name) => name.IndexOf('.') > 0; // want "`name.IndexOf('.') > 0` treats a match at position 0 as no match"

    bool Found(string name) => name.IndexOf('.') >= 0;
}
"#,
    );
}
#[test]
fn char_as_builder_capacity() {
    example(
        "char-as-builder-capacity",
        r#"
using System.Text;

class Lists
{
    string Start()
    {
        var sb = new StringBuilder('['); // want "`'['` is taken as the capacity of the builder, not as its text"
        var ok = new StringBuilder("[");
        return sb.ToString() + ok;
    }
}
"#,
    );
}
#[test]
fn array_equals_reference() {
    example(
        "array-equals-reference",
        r#"
class Keys
{
    bool Same(byte[] a, byte[] b) => a.Equals(b); // want "`Equals` on arrays compares references, not elements"

    bool Same(string a, string b) => a.Equals(b);
}
"#,
    );
}
#[test]
fn ignored_immutable_result() {
    example(
        "ignored-immutable-result",
        r#"
using System;
using System.Collections.Immutable;

class Schedule
{
    void Move(DateTime start, ImmutableList<int> items)
    {
        start.AddDays(1); // want "the result of `AddDays` is dropped; the value itself does not change"
        items.Add(3); // want "the result of `Add` is dropped; the value itself does not change"
        var next = start.AddDays(1);
        Use(next);
    }

    void Use(DateTime value) { }
}
"#,
    );
}
#[test]
fn ignored_pure_call() {
    example(
        "ignored-pure-call",
        r#"
using System;
using System.IO;

class Files
{
    string Locate(string dir, int a, int b)
    {
        Math.Max(a, b); // want "the result of `Math.Max` is dropped, so the call does nothing"
        Path.Combine(dir, "x"); // want "the result of `Path.Combine` is dropped, so the call does nothing"
        Console.WriteLine(dir);
        return Path.Combine(dir, "y");
    }
}
"#,
    );
}
#[test]
fn empty_guid_created() {
    example(
        "empty-guid-created",
        r#"
using System;

class Ids
{
    Guid Next() => new Guid(); // want "`new Guid()` is the empty GUID"

    Guid Fresh() => Guid.NewGuid();

    Guid Parse(string s) => new Guid(s);
}
"#,
    );
}
#[test]
fn returned_postfix_increment() {
    example(
        "returned-postfix-increment",
        r#"
class Counter
{
    int total;

    int Next(int n)
    {
        return n++; // want "`return n++` returns the old value and loses the change"
    }

    int Field()
    {
        return total++;
    }
}
"#,
    );
}
#[test]
fn overwritten_before_read() {
    example(
        "overwritten-before-read",
        r#"
class Totals
{
    int Sum(int a, int b)
    {
        int total = 0;
        total = a; // want "the value assigned to `total` is replaced on the next statement before it is read"
        total = b;
        int kept = 0;
        kept = a;
        kept = kept + b;
        return total + kept;
    }
}
"#,
    );
}
#[test]
fn parameter_overwritten_unread() {
    example(
        "parameter-overwritten-unread",
        r#"
class Paging
{
    int Page(int size, int index)
    {
        size = 20; // want "the parameter `size` is overwritten before its value is read"
        return size * index;
    }

    int Clamp(int size)
    {
        size = size < 1 ? 1 : size;
        return size;
    }
}
"#,
    );
}
#[test]
fn null_dereferenced_when_null() {
    example(
        "null-dereferenced-when-null",
        r#"
class Files
{
    void Close(Stream s, Stream t)
    {
        if (s == null)
        {
            s.Dispose(); // want "`s` is null here, so this access throws"
        }
        if (t != null)
        {
            t.Flush();
        }
        if (s == null)
        {
            Log(s != null && s.Ready);
        }
        else
        {
            t = Open();
            t.Flush();
        }
    }

    Stream Open() => null;

    void Log(bool b) { }
}

class Stream
{
    public void Dispose() { }

    public void Flush() { }

    public bool Ready => true;
}
"#,
    );
}
#[test]
fn loop_steps_other_variable() {
    example(
        "loop-steps-other-variable",
        r#"
class Grid
{
    void Fill(int[,] cells, int rows, int columns)
    {
        for (int i = 0; i < rows; i++)
        {
            for (int j = 0; j < columns; i++) // want "the loop tests `j` but steps `i`"
            {
                cells[i, j] = 1;
            }
            for (int j = 0; j < columns; j++)
            {
                cells[i, j] = 2;
            }
        }
    }
}
"#,
    );
}
#[test]
fn loop_condition_unchanged() {
    example(
        "loop-condition-unchanged",
        r#"
class Waiting
{
    int Spin(int limit)
    {
        int i = 0;
        int total = 0;
        while (i < limit) // want "nothing in the loop changes `i`, `limit`, and the loop has no other exit"
        {
            total += 2;
        }
        while (i < limit)
        {
            i++;
        }
        bool done = false;
        while (!done)
        {
            done = Step();
        }
        return total;
    }

    bool Step() => true;
}
"#,
    );
}
#[test]
fn negative_hash_index() {
    example(
        "negative-hash-index",
        r#"
class Table
{
    object[] buckets = new object[16];

    object Find(object key) => buckets[key.GetHashCode() % buckets.Length]; // want "a hash code can be negative, and so can this index"

    object Safe(object key) => buckets[(key.GetHashCode() & int.MaxValue) % buckets.Length];
}
"#,
    );
}
#[test]
fn eager_boolean_operator() {
    example(
        "eager-boolean-operator",
        r#"
class Checks
{
    bool Valid(string s) => s != null & s.Length > 0; // want "`s != null & s.Length > 0` evaluates both sides; `&&` stops early"

    bool Short(string s) => s != null && s.Length > 0;

    int Mask(int a, int b) => a & b;
}
"#,
    );
}
#[test]
fn unreachable_statement() {
    example(
        "unreachable-statement",
        r#"
class Flow
{
    int Pick(int a)
    {
        if (a > 0)
        {
            return 1;
            a = 2; // want "this statement can never run"
        }
        return a;

        int Helper() => 3;
    }
}
"#,
    );
}
#[test]
fn discarded_iterator_call() {
    example(
        "discarded-iterator-call",
        r#"
using System.Collections;

class Fader
{
    void Start()
    {
        FadeOut(); // want "`FadeOut` is an iterator; calling it without enumerating the result runs nothing"
        Run(FadeOut());
    }

    IEnumerator FadeOut()
    {
        yield return null;
    }

    void Run(IEnumerator routine) { }
}
"#,
    );
}

#[test]
fn loop_runs_once() {
    example(
        "loop-runs-once",
        r#"
using System.Collections.Generic;

class Scanner
{
    int First(int[] items)
    {
        for (int i = 0; i < items.Length; i++) // want "this loop ends every pass with `return`, so it runs at most once"
        {
            if (items[i] > 0)
            {
                items[i] = 0;
            }
            return items[i];
        }
        return -1;
    }

    void Drain(Queue<int> queue)
    {
        while (queue.Count > 0) // want "this loop ends every pass with `break`, so it runs at most once"
        {
            queue.Dequeue();
            break;
        }
    }

    int Retry(Queue<int> queue)
    {
        while (queue.Count > 0)
        {
            int next = queue.Dequeue();
            if (next < 0)
            {
                continue;
            }
            return next;
        }
        for (int i = 0; i < 3; i++)
        {
            if (i == 2)
            {
                break;
            }
        }
        do
        {
            if (queue.Count == 0)
            {
                break;
            }
            queue.Dequeue();
            break;
        }
        while (false);
        foreach (int item in queue)
        {
            return item;
        }
        while (queue.Count > 0) // want "this loop ends every pass with `return`, so it runs at most once"
        {
            for (int j = 0; j < 2; j++)
            {
                continue;
            }
            return 1;
        }
        return 0;
    }
}
"#,
    );
}

#[test]
fn reversed_assign_operator() {
    example(
        "reversed-assign-operator",
        r#"
class Counter
{
    int total;
    bool open;

    void Add(int n, bool closed)
    {
        total =+ n; // want "`=+` assigns `+n`; `+=` may have been meant"
        total =- 1; // want "`=-` assigns `-1`; `-=` may have been meant"
        if (open =! closed) // want "`=!` assigns `!closed`; `!=` may have been meant"
        {
        }
        total = -1;
        total =-1;
        total = +n;
        total += n;
        open = !closed;
        open =! closed;
    }
}
"#,
    );
}

#[test]
fn reversed_assign_operator_fix() {
    let wrap = |body: &str| {
        format!("class C\n{{\n    int t;\n    void F(int n)\n    {{\n        {body}\n    }}\n}}\n")
    };
    assert_eq!(
        fixed("reversed-assign-operator", &wrap("t =+ n;")),
        (wrap("t += n;"), vec![Applicability::Suggestion])
    );
    assert_eq!(
        fixed("reversed-assign-operator", &wrap("t =- 2;")),
        (wrap("t -= 2;"), vec![Applicability::Suggestion])
    );
}

#[test]
fn misleading_indentation() {
    example_where_comments_matter(
        "misleading-indentation",
        r#"
class Guard
{
    int count;

    void Check(bool ready, int[] items)
    {
        if (ready)
            count++;
            count--; // want "this statement is indented like the body above it but runs after it"
        if (ready)
        count++; // want "this body is not indented deeper than the statement it belongs to"
        foreach (int item in items)
            count += item;
        count = 0;
        if (ready) count++;
        count--;
        for (int i = 0; i < 2; i++)
        for (int j = 0; j < 2; j++)
            count++;
        if (ready)
            count++;
        else
            count--;
        count = 1;
        if (ready)
        {
            count++;
        }
            count--;
    }
}
"#,
    );
}

#[test]
fn overwritten_entry() {
    example(
        "overwritten-entry",
        r#"
using System.Collections.Generic;

class Headers
{
    void Fill(Dictionary<int, string> map, int[] slots, int i)
    {
        map[1] = "text/html"; // want "`map[1]` is assigned again on the next statement before it is read"
        map[1] = "application/json";
        map[2] = "a";
        map[3] = "b";
        slots[i] = 1;
        slots[i] = slots[i] + 1;
        slots[i++] = 1;
        slots[i++] = 2;
        try
        {
            slots[0] = 1;
            slots[0] = 2;
        }
        finally
        {
        }
    }
}
"#,
    );
}

#[test]
fn self_bulk_operation() {
    example(
        "self-bulk-operation",
        r#"
using System.Collections.Generic;
using System.Linq;

class Sets
{
    void Merge(HashSet<int> seen, HashSet<int> other, List<int> list)
    {
        seen.UnionWith(seen); // want "`seen` is passed to its own `UnionWith`, which changes nothing"
        seen.ExceptWith(seen); // want "`seen` is passed to its own `ExceptWith`, which removes every element"
        bool same = list.SequenceEqual(list); // want "`list` is passed to its own `SequenceEqual`, which is always true"
        list.AddRange(list); // want "`list` is passed to its own `AddRange`, which doubles the collection"
        seen.UnionWith(other);
        bool both = list.SequenceEqual(other);
        Next().UnionWith(Next());
    }

    HashSet<int> Next() => new HashSet<int>();
}
"#,
    );
}

#[test]
fn swapped_arguments() {
    example(
        "swapped-arguments",
        r#"
class Shapes
{
    int Area(int width, int height) => width * height;

    int Span(int low, int high)
    {
        if (low > high)
        {
            return Span(high, low);
        }
        return high - low;
    }

    int Box(int width, int height, int depth)
    {
        int a = Area(height, width); // want "`height` and `width` are passed to `Area` in the order of each other's parameters"
        int c = Area(depth, width);
        int d = Area(width: height, height: width);
        return this.Area(height, width) + a + c + d; // want "`height` and `width` are passed to `Area` in the order of each other's parameters"
    }

    int Both(int width, int height) => Area(width, height) + Area(height, width);

    int Turned(int width, int height)
    {
        int reversed = Area(height, width);
        return reversed;
    }

    int Ratio(int x, int y, int min, int max) => Scale(y, x) + Clamp(max, min);

    int Scale(int x, int y) => x / y;

    int Clamp(int min, int max) => max - min;
}
"#,
    );
}

#[test]
fn static_field_read_before_initialized() {
    example(
        "static-field-read-before-initialized",
        r#"
using System;

class Limits
{
    static readonly int Total = Base * 2; // want "`Base` is read before its initializer below has run"
    static readonly int Base = 10;
    static readonly int After = Base + 1;
    const int Fixed = Later;
    const int Later = 3;
    static readonly Func<int> Lazy = () => Max;
    static readonly int Max = 5;
    static readonly string Label = nameof(Name);
    static readonly string Name = "n";
    static readonly Options Defaults = new Options { Size = 1 };
    static readonly int Size = 4;
}

class Options
{
    public int Size { get; set; }
}
"#,
    );
}

#[test]
fn accessor_wrong_field() {
    example(
        "accessor-wrong-field",
        r#"
class Box
{
    private int _width;
    private int _height;
    private int _lastWidth;

    public int Width
    {
        get { return _width; }
        set { _width = value; }
    }

    public int Height
    {
        get { return _width; } // want "the `get` of `Height` returns `_width`, not `_height`"
        set => this._width = value; // want "the `set` of `Height` assigns `_width`, not `_height`"
    }

    public int PreviousWidth => _lastWidth;

    public int LastWidth
    {
        get { return _lastWidth; }
    }

    public int Depth
    {
        get { return _lastWidth; }
    }
}

class Margin
{
    private int _top;
    private int _left;

    public int Top => _top;

    public int Left
    {
        get { return _top; }
    }

    public string Describe() => _left.ToString();
}
"#,
    );
}
