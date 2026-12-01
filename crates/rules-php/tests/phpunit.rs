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

#[test]
fn test_without_assertion() {
    example(
        "test-without-assertion",
        r#"<?php
namespace Tests\Feature;

use PHPUnit\Framework\Attributes\DoesNotPerformAssertions;
use PHPUnit\Framework\Attributes\Test;
use Tests\TestCase;

class SongBookmarkTest extends TestCase
{
    public function testStoresBookmark(): void // want "`testStoresBookmark` makes no assertion"
    {
        $this->actingAs($this->user)->post('/api/bookmarks', ['position' => 12]);
    }

    #[Test]
    public function deletesBookmark(): void // want "`deletesBookmark` makes no assertion"
    {
        $bookmark = SongBookmark::factory()->create();
        $bookmark->delete();
    }

    public function testListsBookmarks(): void
    {
        $this->getJson('/api/bookmarks')->assertOk()->assertJsonCount(2);
    }

    public function testRejectsGuests(): void
    {
        $this->expectException(AuthenticationException::class);
        (new BookmarkService())->store(null, 12);
    }

    public function testNotifies(): void
    {
        $this->mock(Notifier::class, fn ($mock) => $mock->shouldReceive('send')->once());
        $this->post('/api/bookmarks', ['position' => 1]);
        Mail::assertSent(BookmarkMail::class);
    }

    public function testUsesHelper(): void
    {
        $this->storeAndCheck(3);
    }

    public function testUsesInheritedHelper(): void
    {
        $this->assertBookmarkCount(3);
        $this->seeBookmarks();
    }

    public function testUsesQuietHelper(): void // want "`testUsesQuietHelper` makes no assertion"
    {
        $this->store(3);
    }

    #[DoesNotPerformAssertions]
    public function testDoesNotThrow(): void
    {
        (new BookmarkService())->warm();
    }

    /**
     * @doesNotPerformAssertions
     */
    public function testAlsoDoesNotThrow(): void
    {
        (new BookmarkService())->warm();
    }

    public function testNotWrittenYet(): void
    {
    }

    public function testRunsTheFilter(): void
    {
        add_filter('bookmark_title', [$this, 'checkTitle']);
        apply_filters('bookmark_title', 'x');
    }

    public function testImportFailsSilently(): void
    {
        (new BookmarkImporter())->import('broken.json');
    }

    /**
     * @expectedDeprecated old_bookmark_api
     */
    public function testOldApi(): void
    {
        old_bookmark_api();
    }

    public function checkTitle($title)
    {
        $this->assertSame('x', $title);
        return $title;
    }

    public function testSkipped(): void
    {
        $this->markTestSkipped('later');
    }

    private function storeAndCheck(int $position): void
    {
        $this->post('/api/bookmarks', ['position' => $position]);
        $this->assertDatabaseHas('song_bookmarks', ['position' => $position]);
    }

    private function store(int $position): void
    {
        $this->post('/api/bookmarks', ['position' => $position]);
    }
}
"#,
    );
}

#[test]
fn test_without_assertion_in_hooks_and_other_classes() {
    example(
        "test-without-assertion",
        r"<?php
use Tests\TestCase;

class TearDownTest extends TestCase
{
    public function testRuns(): void
    {
        $this->service->run();
    }

    protected function tearDown(): void
    {
        $this->assertSame([], $this->service->errors());
        parent::tearDown();
    }
}

class Helper
{
    public function testConnection(): void
    {
        $this->client->ping();
    }
}
",
    );
}

#[test]
fn data_provider_not_static() {
    example(
        "data-provider-not-static",
        r#"<?php
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

class PositionTest extends TestCase
{
    #[DataProvider('positions')]
    public function testFormats(int $seconds, string $text): void
    {
        $this->assertSame($text, Position::format($seconds));
    }

    public function positions(): array // want "the data provider `positions` is not static"
    {
        return [[0, '0:00'], [61, '1:01']];
    }

    #[DataProvider('invalid')]
    #[\PHPUnit\Framework\Attributes\DataProvider('negative')]
    public function testRejects(int $seconds): void
    {
        $this->expectException(InvalidArgumentException::class);
        Position::format($seconds);
    }

    public static function invalid(): array
    {
        return [[PHP_INT_MAX]];
    }

    public function negative(): iterable // want "the data provider `negative` is not static"
    {
        yield [-1];
    }

    /**
     * @dataProvider legacy
     */
    public function testLegacy(int $seconds): void
    {
        $this->assertIsString(Position::format($seconds));
    }

    public function legacy(): array
    {
        return [[1]];
    }
}
"#,
    );
}

#[test]
fn dump_and_die() {
    example(
        "dump-and-die",
        r#"<?php
class SongBookmarkTest extends TestCase
{
    public function testStores(): void
    {
        $response = $this->post('/api/bookmarks', ['position' => 12]);
        dd($response->json()); // want "`dd()` prints the value and ends the script here"
        $response->dd(); // want "`dd()` prints the value and ends the script here"
        Song::query()->where('id', 1)->dd(); // want "`dd()` prints the value and ends the script here"
        $this->dd();
        $response->assertCreated();
    }
}
"#,
    );
    example(
        "dump-and-die",
        r"<?php
function dd($value)
{
    echo json_encode($value);
}

dd([1, 2]);
",
    );
}

#[test]
fn code_after_test_skipped() {
    example(
        "code-after-test-skipped",
        r#"<?php
use PHPUnit\Framework\TestCase;

class ImportTest extends TestCase
{
    public function testImports(): void
    {
        $this->markTestSkipped('needs the API');
        $result = (new Importer())->run(); // want "this never runs: `markTestSkipped` before it throws"
        $this->assertCount(3, $result);
    }

    public function testExports(): void
    {
        if (!extension_loaded('zip')) {
            $this->markTestSkipped('needs zip');
            return;
        }
        $this->assertTrue((new Exporter())->run());
    }

    public function testParses(): void
    {
        try {
            (new Parser())->parse('{');
            $this->fail('no exception');
        } catch (ParseError $e) {
            $this->assertSame(1, $e->getLine());
        }
        $this->markTestIncomplete('more cases');
    }

    public function testLater(): void
    {
        $this->markTestIncomplete();
        self::assertTrue(false); // want "this never runs: `markTestIncomplete` before it throws"
    }
}

class Report
{
    public function run(): void
    {
        $this->fail();
        $this->log();
    }
}
"#,
    );
}
