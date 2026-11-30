//! The rules about tests written with `PHPUnit`.

mod common;

use common::example;

#[test]
fn phpunit_fail_caught() {
    example(
        "phpunit-fail-caught",
        r#"<?php
namespace App\Tests;

use Exception;
use PHPUnit\Framework\TestCase;

class ParserTest extends TestCase
{
    public function testRejectsBadInput(): void
    {
        try {
            (new Parser())->parse('{');
            $this->fail('no exception'); // want "takes the failure that `fail()` throws"
        } catch (Exception $e) {
        }
        try {
            (new Parser())->parse('[');
            self::fail('no exception'); // want "takes the failure"
        } catch (\Throwable) {
            $this->addToAssertionCount(1);
        }
        try {
            (new Parser())->parse('(');
            $this->fail('no exception');
        } catch (ParseError $e) {
        }
        try {
            (new Parser())->parse(')');
            $this->fail('no exception');
        } catch (\Exception $e) {
            $this->assertInstanceOf(ParseError::class, $e);
        }
        try {
            (new Parser())->parse('<');
            $this->fail('no exception');
        } catch (\RuntimeException $e) {
            throw $e;
        }
        try {
            (new Parser())->parse('>');
            $this->fail('no exception');
        } catch (\App\Exception $e) {
        }
        try {
            (new Parser())->parse('!');
            $this->fail();
        } catch (ParseError $e) {
            $this->assertSame(1, $e->getLine());
        } catch (\Exception) {
            $this->fail();
        }
    }
}

class Helper
{
    public function run($test)
    {
        try {
            $test->fail('x');
        } catch (\Exception $e) {
        }
    }
}
"#,
    );
}

#[test]
fn assertion_after_expected_exception() {
    example(
        "assertion-after-expected-exception",
        r#"<?php
class OrderTest extends TestCase
{
    public function testRejectsNegativeAmount(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $order = $this->factory->make(-1);
        $this->assertNull($order); // want "this assertion never runs"
        $this->assertSame(0, $this->factory->count());
    }

    public function testThrowsInsideAssertion(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->assertNull($this->factory->make(-1));
    }

    public function testChecksBefore(): void
    {
        $this->assertSame(0, $this->factory->count());
        $this->expectException(InvalidArgumentException::class);
        $this->factory->make(-1);
    }

    public function testFailingAssertion(): void
    {
        $this->expectException(AssertionFailedError::class);
        $value = compute();
        $this->assertTrue($value);
    }

    public function testWithTry(): void
    {
        $this->expectException(InvalidArgumentException::class);
        try {
            $this->factory->make(-1);
        } finally {
            $this->cleaned = true;
        }
        $this->assertTrue($this->cleaned);
    }
}
"#,
    );
}

#[test]
fn assertion_compares_value_to_itself() {
    example(
        "assertion-compares-value-to-itself",
        r#"<?php
class PriceTest extends TestCase
{
    public function testTotal(): void
    {
        $expected = 10;
        $actual = $this->cart->total();
        $this->assertSame($expected, $expected); // want "both sides of this assertion are the same expression"
        self::assertEquals($this->cart->items, $this->cart->items); // want "both sides"
        $this->assertSame($expected, $actual);
        $this->assertSame($this->container->get('a'), $this->container->get('a'));
        $this->assertCount($n, $n);
    }
}
"#,
    );
}

#[test]
fn test_method_not_public() {
    example(
        "test-method-not-public",
        r#"<?php
class NameTest extends TestCase
{
    private function testRejectsEmptyName(): void // want "`testRejectsEmptyName` is not public"
    {
        $this->assertFalse(valid(''));
    }

    protected function test_trims_spaces(): void // want "`test_trims_spaces` is not public"
    {
        $this->assertSame('a', clean(' a '));
    }

    public function testAcceptsName(): void
    {
        $this->testValue('Ann');
    }

    private function testValue(string $name): void
    {
        $this->assertTrue(valid($name));
    }

    private function testable(): bool
    {
        return true;
    }
}

class NotATest
{
    private function testSomething(): void
    {
    }
}
"#,
    );
}

#[test]
fn assertion_arguments_swapped() {
    example(
        "assertion-arguments-swapped",
        r#"<?php
class UserTest extends TestCase
{
    public function testName(): void
    {
        $this->assertSame($this->user->name(), 'Ann'); // want "the expected value comes first"
        self::assertEquals($count, 3); // want "the expected value comes first"
        $this->assertSame('Ann', $this->user->name());
        $this->assertSame(Status::ACTIVE, 'active');
        $this->assertSame(PHP_EOL, "\n");
        $this->assertSame(-1, 1);
        $this->assertSame($expected, $actual);
        $this->assertCount($items, 3);
    }
}
"#,
    );
}
