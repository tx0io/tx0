mod common;

use common::{example, example_of_whole_file, example_where_comments_matter};

#[test]
fn array_property() {
    example(
        "array-property",
        r#"
public class Report
{
    public string[] Lines { get; set; } // want "the property `Lines` returns an array, `string[]`"

    public byte[] Data { get; set; }

    internal int[] Counts { get; set; }
}
"#,
    );
}
#[test]
fn write_only_property() {
    example(
        "write-only-property",
        r#"
public class Login
{
    private string secret;

    public string Password // want "`Password` can be set but not read"
    {
        set { secret = value; }
    }

    public string User { get; set; }
}
"#,
    );
}
#[test]
fn public_nested_type() {
    example(
        "public-nested-type",
        r#"
public class Parser
{
    public class Options // want "`Options` is public and nested in `Parser`"
    {
    }

    private class State
    {
    }

    public enum Mode
    {
        Fast,
    }
}
"#,
    );
}
#[test]
fn static_member_of_generic_type() {
    example(
        "static-member-of-generic-type",
        r#"
public class Cache<T>
{
    public static void Clear() { } // want "`Clear` is static in the generic type `Cache`"

    public void Add(T item) { }
}
"#,
    );
}
#[test]
fn settable_collection_property() {
    example(
        "settable-collection-property",
        r#"
using System.Collections.Generic;

public class Order
{
    public List<string> Lines { get; set; } // want "the collection property `Lines` has a public setter"

    public List<string> Tags { get; } = new List<string>();

    public List<int> Ids { get; private set; }
}
"#,
    );
}
#[test]
fn concrete_list_in_public_api() {
    example(
        "concrete-list-in-public-api",
        r#"
using System.Collections.Generic;

public class Catalog
{
    public List<string> Names() => new List<string>(); // want "`Names` exposes `List<T>` in its signature"

    public IReadOnlyList<string> Titles() => new List<string>();

    private List<int> Ids() => new List<int>();
}
"#,
    );
}
#[test]
fn out_parameter() {
    example(
        "out-parameter",
        r#"
public class Geometry
{
    public void Split(string text, out string head) // want "`Split` returns `head` through an `out` parameter"
    {
        head = text;
    }

    public bool TryParse(string text, out int value)
    {
        value = 0;
        return true;
    }
}
"#,
    );
}
#[test]
fn many_type_parameters() {
    example(
        "many-type-parameters",
        r#"
public class Mapper<TSource, TTarget, TContext> // want "`Mapper` has 3 type parameters"
{
}

public class Pair<TKey, TValue>
{
}
"#,
    );
}
#[test]
fn readonly_static_literal() {
    example(
        "readonly-static-literal",
        r#"
class Limits
{
    private static readonly int MaxItems = 100; // want "`MaxItems` is `static readonly` with a literal value"
    private const int MinItems = 1;
    public static readonly string Name = "limits";
}
"#,
    );
}
#[test]
fn default_value_initializer() {
    example(
        "default-value-initializer",
        r#"
class Counter
{
    private int count = 0; // want "`count` is initialized to the value it has by default"
    private bool done = false; // want "`done` is initialized to the value it has by default"
    private int start = 1;
    private const int None = 0;
}
"#,
    );
}
#[test]
fn redundant_empty_constructor() {
    example_where_comments_matter(
        "redundant-empty-constructor",
        r#"
class Plain
{
    public Plain() // want "this empty constructor is the one the compiler would generate"
    {
    }

    public void Run() { }
}

class Guarded
{
    private Guarded()
    {
    }
}
"#,
    );
}
#[test]
fn base_only_override() {
    example(
        "base-only-override",
        r#"
class Base
{
    public virtual int Size(int n) => n;
}

class Derived : Base
{
    public override int Size(int n) => base.Size(n); // want "`Size` only calls the base method"
}

class Other : Base
{
    public override int Size(int n) => base.Size(n + 1);
}
"#,
    );
}
#[test]
fn obsolete_without_message() {
    example(
        "obsolete-without-message",
        r#"
using System;

class Api
{
    [Obsolete] // want "`[Obsolete]` has no message"
    public void Old() { }

    [Obsolete("Use New instead.")]
    public void Older() { }
}
"#,
    );
}
#[test]
fn flags_enum_without_zero() {
    example(
        "flags-enum-without-zero",
        r#"
using System;

[Flags]
enum Access // want "the flags enum `Access` has no member for 0"
{
    Read = 1,
    Write = 2,
}

[Flags]
enum Mode
{
    None = 0,
    Fast = 1,
}
"#,
    );
}
#[test]
fn enum_type_suffix() {
    example(
        "enum-type-suffix",
        r#"
enum ColorEnum // want "the enum `ColorEnum` has its kind in its name"
{
    Red,
}

enum Shape
{
    Circle,
}
"#,
    );
}
#[test]
fn interface_without_i_prefix() {
    example(
        "interface-without-i-prefix",
        r#"
interface Repository // want "the interface `Repository` is not named `I...`"
{
}

interface IStore
{
}
"#,
    );
}
#[test]
fn type_parameter_without_t_prefix() {
    example(
        "type-parameter-without-t-prefix",
        r#"
class Box<Item> // want "the type parameter `Item` is not named `T...`"
{
}

class Map<TKey, TValue>
{
}
"#,
    );
}
#[test]
fn type_name_casing() {
    example(
        "type-name-casing",
        r#"
class order // want "the type `order` does not start with a capital letter"
{
}

class Order
{
}
"#,
    );
}
#[test]
fn method_name_casing() {
    example(
        "method-name-casing",
        r#"
class Job
{
    void run() { } // want "the method `run` does not start with a capital letter"

    void Stop() { }

    [System.Runtime.InteropServices.DllImport("libc")]
    static extern int getpid();
}
"#,
    );
}
#[test]
fn local_name_casing() {
    example(
        "local-name-casing",
        r#"
class Totals
{
    int Sum(int First, int second) // want "`First` starts with a capital letter"
    {
        int Total = First + second; // want "`Total` starts with a capital letter"
        int ID = 1;
        return Total + ID;
    }
}
"#,
    );
}
#[test]
fn several_types_in_file() {
    example_of_whole_file(
        "several-types-in-file",
        r#"
class First
{
}

class Second // want "`Second` is another top-level type in this file"
{
    class Nested
    {
    }
}
"#,
    );
}
#[test]
fn type_name_differs_from_file() {
    example_of_whole_file(
        "type-name-differs-from-file",
        r#"
class Mismatch // want "`Mismatch` is declared in a file named `example`"
{
}
"#,
    );
}
#[test]
fn implicit_access_modifier() {
    example_of_whole_file(
        "implicit-access-modifier",
        r#"
public class Account
{
    decimal balance; // want "`balance` has no access modifier and is `private` by default"

    public decimal Balance => balance;

    void Reset() => balance = 0; // want "`Reset` has no access modifier and is `private` by default"

    static Account() { }
}

class Helper // want "`Helper` has no access modifier and is `internal` by default"
{
}
"#,
    );
}
#[test]
fn several_declarators() {
    example(
        "several-declarators",
        r#"
class Size
{
    private int width, height; // want "this declaration declares several variables"

    void Run()
    {
        for (int i = 0, j = 1; i < j; i++)
        {
        }
    }
}
"#,
    );
}
#[test]
fn field_could_be_readonly() {
    example_of_whole_file(
        "field-could-be-readonly",
        r#"
class Service
{
    private string name; // want "`name` is never assigned after construction and could be `readonly`"
    private int calls;

    public Service(string name)
    {
        this.name = name;
    }

    public void Call()
    {
        calls++;
    }

    public string Name => name;
}
"#,
    );
}
#[test]
fn unused_private_field() {
    example_of_whole_file(
        "unused-private-field",
        r#"
class Cache
{
    private int hits;
    private int misses; // want "the private field `misses` is never used"

    public int Hits => hits;
}
"#,
    );
}
#[test]
fn unused_private_method() {
    example(
        "unused-private-method",
        r#"
class Report
{
    public string Render() => Header();

    private string Header() => "head";

    private string Footer() => "foot"; // want "the private method `Footer` is never called"
}
"#,
    );
}
#[test]
fn unused_parameter() {
    example(
        "unused-parameter",
        r#"
class Formatter
{
    public string Run(int a) => Format(a, 2);

    private string Format(int value, int width) // want "the parameter `width` is never used"
    {
        return value.ToString();
    }
}
"#,
    );
}
#[test]
fn unused_local() {
    example(
        "unused-local",
        r#"
class Totals
{
    int Sum(int[] values)
    {
        int count = values.Length; // want "`count` is never used"
        int total = 0;
        foreach (var v in values)
        {
            total += v;
        }
        return total;
    }
}
"#,
    );
}
