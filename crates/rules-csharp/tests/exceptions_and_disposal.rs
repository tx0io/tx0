mod common;

use common::{example, example_where_comments_matter};

#[test]
fn throw_in_getter() {
    example(
        "throw-in-getter",
        r#"
using System;

class Account
{
    private decimal? balance;

    public decimal Balance
    {
        get
        {
            if (balance == null)
            {
                throw new ArgumentException("no balance"); // want "a property getter throws `ArgumentException`"
            }
            return balance.Value;
        }
    }

    public string Owner => throw new InvalidOperationException("not loaded");

    public int this[int i] => throw new ArgumentOutOfRangeException(nameof(i));
}
"#,
    );
}
#[test]
fn throw_in_identity_member() {
    example(
        "throw-in-identity-member",
        r#"
using System;

class Money
{
    public override bool Equals(object other)
    {
        if (other == null)
        {
            throw new ArgumentNullException(nameof(other)); // want "`Equals` throws"
        }
        return false;
    }

    public override int GetHashCode() => throw new NotImplementedException();

    public override string ToString() => throw new InvalidOperationException(); // want "`ToString` throws"

    public void Check() => throw new InvalidOperationException();
}
"#,
    );
}
#[test]
fn cause_dropped_in_catch() {
    example(
        "cause-dropped-in-catch",
        r#"
using System;
using System.IO;

class Loader
{
    string Read(string path)
    {
        try
        {
            return File.ReadAllText(path);
        }
        catch (IOException e)
        {
            throw new InvalidOperationException("cannot read " + path); // want "the new exception does not keep `e` as its cause"
        }
    }

    string Wrapped(string path)
    {
        try
        {
            return File.ReadAllText(path);
        }
        catch (IOException e)
        {
            throw new InvalidOperationException("cannot read " + path, e);
        }
    }
}
"#,
    );
}
#[test]
fn swapped_argument_exception_arguments() {
    example(
        "swapped-argument-exception-arguments",
        r#"
using System;

class Guards
{
    void Check(string name, int count)
    {
        if (name == null) throw new ArgumentNullException("name must be set"); // want "the first argument of `ArgumentNullException` is the parameter name"
        if (count < 0) throw new ArgumentException(nameof(count)); // want "the first argument of `ArgumentException` is the message"
        if (count > 9) throw new ArgumentOutOfRangeException(nameof(count), "too many");
        if (count == 5) throw new ArgumentException("five is not allowed", nameof(count));
    }
}
"#,
    );
}
#[test]
fn exception_name_suffix() {
    example(
        "exception-name-suffix",
        r#"
using System;

class Timeout : Exception // want "`Timeout` is an exception but not named `...Exception`"
{
}

class QuotaExceededException : InvalidOperationException
{
}
"#,
    );
}
#[test]
fn exception_without_standard_constructors() {
    example(
        "exception-without-standard-constructors",
        r#"
using System;

public class ParseException : Exception // want "`ParseException` has no constructor (), (string, Exception)"
{
    public ParseException(string message) : base(message) { }
}

public class FullException : Exception
{
    public FullException() { }

    public FullException(string message) : base(message) { }

    public FullException(string message, Exception inner) : base(message, inner) { }
}
"#,
    );
}
#[test]
fn not_implemented_thrown() {
    example(
        "not-implemented-thrown",
        r#"
using System;

class Exporter
{
    public void Export() => throw new NotImplementedException(); // want "`NotImplementedException` is thrown here"

    public void Import() => throw new NotSupportedException();
}
"#,
    );
}
#[test]
fn type_tested_in_catch() {
    example(
        "type-tested-in-catch",
        r#"
using System;
using System.IO;

class Copier
{
    void Copy()
    {
        try
        {
            Run();
        }
        catch (Exception e)
        {
            if (e is IOException) // want "the caught exception is sorted by type inside the `catch`"
            {
                return;
            }
            throw;
        }
    }

    void Run() { }
}
"#,
    );
}
#[test]
fn empty_finally() {
    example_where_comments_matter(
        "empty-finally",
        r#"
class Cleanup
{
    void Run()
    {
        try
        {
            Work();
        }
        finally // want "this `finally` block is empty"
        {
        }
        try
        {
            Work();
        }
        finally
        {
            // nothing to release yet
        }
    }

    void Work() { }
}
"#,
    );
}
#[test]
fn finalizer_not_suppressed() {
    example(
        "finalizer-not-suppressed",
        r#"
using System;

class Handle : IDisposable
{
    ~Handle() { Release(); }

    public void Dispose() // want "`Dispose` does not call `GC.SuppressFinalize(this)`, though the class has a finalizer"
    {
        Release();
    }

    void Release() { }
}

class Safe : IDisposable
{
    ~Safe() { }

    public void Dispose()
    {
        GC.SuppressFinalize(this);
    }
}
"#,
    );
}
#[test]
fn suppress_finalize_other_object() {
    example(
        "suppress-finalize-other-object",
        r#"
using System;

class Owner : IDisposable
{
    private readonly object inner = new object();

    public void Dispose()
    {
        GC.SuppressFinalize(inner); // want "`GC.SuppressFinalize` is given another object than `this`"
    }
}
"#,
    );
}
#[test]
fn disposed_object_returned() {
    example(
        "disposed-object-returned",
        r#"
using System.IO;

class Files
{
    Stream Open(string path)
    {
        using var stream = File.OpenRead(path);
        return stream; // want "`stream` is disposed by its `using` as the method returns it"
    }

    Stream Keep(string path)
    {
        var stream = File.OpenRead(path);
        return stream;
    }

    string Read(string path)
    {
        using (var reader = new StreamReader(path))
        {
            return reader.ReadToEnd();
        }
    }
}
"#,
    );
}
#[test]
fn using_variable_disposed() {
    example(
        "using-variable-disposed",
        r#"
using System.IO;

class Files
{
    void Copy(string path)
    {
        using (var stream = File.OpenRead(path))
        {
            stream.CopyTo(Stream.Null);
            stream.Dispose(); // want "`stream` is disposed here and again by its `using`"
        }
        var other = File.OpenRead(path);
        other.Dispose();
    }
}
"#,
    );
}
#[test]
fn disposable_owner_not_disposable() {
    example(
        "disposable-owner-not-disposable",
        r#"
using System.Threading;

class Poller
{
    private readonly CancellationTokenSource stop = new CancellationTokenSource(); // want "`Poller` owns the `CancellationTokenSource` in `stop` but is not disposable"
    private readonly object gate = new object();
}

class Owner : System.IDisposable
{
    private readonly CancellationTokenSource stop = new CancellationTokenSource();

    public void Dispose() => stop.Dispose();
}
"#,
    );
}
#[test]
fn disposable_field_not_disposed() {
    example(
        "disposable-field-not-disposed",
        r#"
using System;
using System.Threading;

class Worker : IDisposable
{
    private readonly CancellationTokenSource stop = new CancellationTokenSource();
    private readonly SemaphoreSlim gate = new SemaphoreSlim(1); // want "`gate` holds a `SemaphoreSlim` that no dispose method releases"

    public void Dispose()
    {
        stop.Cancel();
        stop.Dispose();
    }
}
"#,
    );
}
#[test]
fn equals_without_get_hash_code() {
    example(
        "equals-without-get-hash-code",
        r#"
class Point
{
    public int X;

    public override bool Equals(object other) => other is Point p && p.X == X; // want "`Point` overrides `Equals` but not `GetHashCode`"
}

class Size
{
    public int W;

    public override bool Equals(object other) => other is Size s && s.W == W;

    public override int GetHashCode() => W;
}
"#,
    );
}
#[test]
fn equality_operator_without_equals() {
    example(
        "equality-operator-without-equals",
        r#"
class Version
{
    public int Major;

    public static bool operator ==(Version a, Version b) => a.Major == b.Major; // want "`Version` defines `==` but does not override `Equals`"

    public static bool operator !=(Version a, Version b) => !(a == b);
}
"#,
    );
}
#[test]
fn to_string_returns_null() {
    example(
        "to-string-returns-null",
        r#"
class Node
{
    public string Name;

    public override string ToString()
    {
        if (Name == null)
        {
            return null; // want "`ToString` returns `null`"
        }
        return Name;
    }
}
"#,
    );
}
#[test]
fn equals_casts_unchecked() {
    example(
        "equals-casts-unchecked",
        r#"
class Key
{
    public int Id;

    public override bool Equals(object obj)
    {
        var other = (Key)obj; // want "the argument of `Equals` is cast without checking its type"
        return other.Id == Id;
    }

    public override int GetHashCode() => Id;
}

class SafeKey
{
    public int Id;

    public override bool Equals(object obj)
    {
        if (obj == null || obj.GetType() != GetType())
        {
            return false;
        }
        return ((SafeKey)obj).Id == Id;
    }

    public override int GetHashCode() => Id;
}
"#,
    );
}
