mod common;

use common::example;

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
