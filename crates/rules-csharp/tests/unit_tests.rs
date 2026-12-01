mod common;

use common::example;

#[test]
fn test_method_not_public() {
    example(
        "test-method-not-public",
        r#"
using Xunit;

public class MathTests
{
    [Fact]
    void Adds() // want "the test `Adds` is not public and never runs"
    {
        Assert.Equal(2, 1 + 1);
    }

    [Fact]
    public void Subtracts()
    {
        Assert.Equal(0, 1 - 1);
    }
}
"#,
    );
}

#[test]
fn test_class_not_public() {
    example(
        "test-class-not-public",
        r#"
using Microsoft.VisualStudio.TestTools.UnitTesting;

[TestClass]
class ParserTests // want "the test class `ParserTests` is not public and none of its tests run"
{
    [TestMethod]
    public void Parses() { }
}
"#,
    );
}

#[test]
fn theory_without_data() {
    example(
        "theory-without-data",
        r#"
using Xunit;

public class Parsing
{
    [Theory] // no data
    public void Empty(int n) // want "the theory `Empty` has no data"
    {
    }

    [Theory]
    [InlineData(1)]
    public void One(int n)
    {
    }
}
"#,
    );
}

#[test]
fn fact_with_parameters() {
    example(
        "fact-with-parameters",
        r#"
using Xunit;

public class Sums
{
    [Fact]
    public void Adds(int a) // want "the test `Adds` has parameters that nothing supplies"
    {
    }

    [Fact]
    public void Works()
    {
    }

    [Fact]
    [Theory]
    [InlineData(42, "Hello world")]
    public void Both(int value, string text)
    {
    }
}
"#,
    );
}

#[test]
fn test_data_arity() {
    example(
        "test-data-arity",
        r#"
using Xunit;

public class Ranges
{
    [Theory]
    [InlineData(1, 2)]
    [InlineData(3)] // want "`InlineData` passes 1 value(s) to a test with 2 parameter(s)"
    public void Within(int low, int high)
    {
    }

    [Theory]
    [InlineData(1, 2, 3)]
    public void Many(params int[] values)
    {
    }

    [Theory]
    [InlineData()]
    [InlineData(5)]
    public void Defaults([Optional] int low, [Optional, DefaultParameterValue(9)] int high)
    {
    }
}
"#,
    );
}

#[test]
fn duplicate_test_data() {
    example(
        "duplicate-test-data",
        r#"
using Xunit;

public class Parsing
{
    [Theory]
    [InlineData("1")]
    [InlineData("2")]
    [InlineData("1")] // want "this data row repeats an earlier one"
    public void Parses(string text)
    {
    }
}
"#,
    );
}

#[test]
fn test_without_assertion() {
    example(
        "test-without-assertion",
        r#"
using Xunit;

public class Orders
{
    [Fact]
    public void Creates() // want "the test `Creates` asserts nothing"
    {
        var order = new object();
        order.ToString();
    }

    [Fact]
    public void Counts()
    {
        Assert.Equal(1, 1);
    }
}
"#,
    );
}

#[test]
fn unawaited_throws_assertion() {
    example(
        "unawaited-throws-assertion",
        r#"
using System;
using System.Threading.Tasks;
using Xunit;

public class Client
{
    [Fact]
    public async Task Rejects()
    {
        Assert.ThrowsAsync<ArgumentException>(() => Send(null)); // want "`ThrowsAsync` is not awaited, so it never fails the test"
        await Assert.ThrowsAsync<ArgumentException>(() => Send(null));
    }

    Task Send(string s) => Task.CompletedTask;
}
"#,
    );
    example(
        "unawaited-throws-assertion",
        r#"
using System;
using System.Threading.Tasks;
using NUnit.Framework;
using Shouldly;
using FluentAssertions;

[TestFixture]
public class Colours
{
    [Test]
    public async Task Rejects()
    {
        Assert.ThrowsAsync<ArgumentException>(async () => await Send(null));
        Assert.CatchAsync(async () => await Send(null));
        Should.ThrowAsync<ArgumentException>(() => Send(null)); // want "`ThrowAsync` is not awaited"
        await Should.ThrowAsync<ArgumentException>(() => Send(null));
        Func<Task> act = () => Send(null);
        act.ShouldThrowAsync<ArgumentException>(); // want "`ShouldThrowAsync` is not awaited"
        act.Should().ThrowAsync<ArgumentException>(); // want "`ThrowAsync` is not awaited"
        await act.Should().ThrowAsync<ArgumentException>();
        Assert.ThatAsync(() => Send(null), Throws.Exception); // want "`ThatAsync` is not awaited"
    }

    Task Send(string s) => Task.CompletedTask;
}
"#,
    );
}

#[test]
fn expected_value_second() {
    example(
        "expected-value-second",
        r#"
using Xunit;

public class Totals
{
    [Fact]
    public void Sums()
    {
        int total = 2 + 2;
        Assert.Equal(total, 4); // want "the expected value is passed second"
        Assert.Equal(4, total);
    }
}
"#,
    );
}

#[test]
fn boolean_assert_of_comparison() {
    example(
        "boolean-assert-of-comparison",
        r#"
using Xunit;

public class Totals
{
    [Fact]
    public void Sums()
    {
        int total = 4;
        Assert.True(total == 4); // want "a comparison is asserted as a boolean, which hides both values on failure"
        Assert.True(total > 0);
    }
}
"#,
    );
}

#[test]
fn equality_assert_of_null_or_bool() {
    example(
        "equality-assert-of-null-or-bool",
        r#"
using Xunit;

public class Lookup
{
    [Fact]
    public void Finds()
    {
        object found = null;
        Assert.Equal(null, found); // want "an equality assertion compares with `null`"
        Assert.Null(found);
    }
}
"#,
    );
}

#[test]
fn constant_assertion() {
    example(
        "constant-assertion",
        r#"
using Xunit;

public class Placeholder
{
    [Fact]
    public void Works()
    {
        Assert.True(true); // want "this assertion of a literal never fails"
        Assert.True(1 + 1 == 2);
    }
}
"#,
    );
}

#[test]
fn sleep_in_test() {
    example(
        "sleep-in-test",
        r#"
using System.Threading;
using Xunit;

public class Worker
{
    [Fact]
    public void Finishes()
    {
        Thread.Sleep(500); // want "the test waits a fixed time with `Sleep`"
        Assert.True(Done());
    }

    bool Done() => true;
}
"#,
    );
}

#[test]
fn expected_exception_attribute() {
    example(
        "expected-exception-attribute",
        r#"
using System;
using Microsoft.VisualStudio.TestTools.UnitTesting;

[TestClass]
public class Parser
{
    [TestMethod]
    [ExpectedException(typeof(FormatException))] // want "the exception may come from any line of the test"
    public void Rejects() { }
}
"#,
    );
}

#[test]
fn skipped_test_without_reason() {
    example(
        "skipped-test-without-reason",
        r#"
using NUnit.Framework;

public class Slow
{
    [Test]
    [Ignore] // want "the test is skipped without a reason"
    public void Runs() { }

    [Test]
    [Ignore("needs a database")]
    public void Queries() { }
}
"#,
    );
}

#[test]
fn count_asserted_zero() {
    example(
        "count-asserted-zero",
        r#"
using System.Collections.Generic;
using Xunit;

public class Queue
{
    [Fact]
    public void StartsEmpty()
    {
        var items = new List<int>();
        Assert.Equal(0, items.Count); // want "a count is compared with 0"
        Assert.Empty(items);
    }
}
"#,
    );
}

#[test]
fn test_setup_wrong_signature() {
    example(
        "test-setup-wrong-signature",
        r#"
using Microsoft.VisualStudio.TestTools.UnitTesting;

[TestClass]
public class Database
{
    [ClassInitialize]
    public void Setup(TestContext context) { } // want "`Setup` must be public static and take one `TestContext`"

    [TestInitialize]
    public void Before() { }
}
"#,
    );
}
