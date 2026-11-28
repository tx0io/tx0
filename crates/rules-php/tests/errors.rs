//! The rules about how exceptions are thrown and caught.

mod common;

use common::example;

#[test]
fn catch_generic_exception() {
    example(
        "catch-generic-exception",
        r#"<?php
try {
    save();
} catch (\Exception $e) { // want "`Exception` catches more than the code here can be expected to throw"
    log_it($e);
} catch (PDOException $e) {
    retry();
}
"#,
    );
}

#[test]
fn throw_generic_exception() {
    example(
        "throw-generic-exception",
        r#"<?php
function find($id)
{
    if (!$id) {
        throw new Exception('not found'); // want "a plain exception can only be caught with all others"
    }
    throw new InvalidArgumentException('bad id');
}
"#,
    );
}

#[test]
fn exception_cause_dropped() {
    example(
        "exception-cause-dropped",
        r#"<?php
function save($db)
{
    try {
        $db->save();
    } catch (PDOException $e) {
        throw new StorageException('save failed'); // want "the new exception drops the caught `$e`"
    }
    try {
        $db->save();
    } catch (PDOException $e) {
        throw new StorageException('save failed', 0, $e);
    }
}
"#,
    );
}

#[test]
fn exception_without_message() {
    example(
        "exception-without-message",
        r#"<?php
function check($x)
{
    if (!$x) {
        throw new RuntimeException(); // want "this exception has no message"
    }
    throw new OrderNotFound();
}
"#,
    );
}

#[test]
fn unused_catch_variable() {
    example(
        "unused-catch-variable",
        r#"<?php
try {
    load();
} catch (NotFound $e) { // want "`$e` is never used"
    $value = null;
} catch (Failed $f) {
    report($f);
}
"#,
    );
}

#[test]
fn unqualified_catch_in_namespace() {
    example(
        "unqualified-catch-in-namespace",
        r#"<?php
namespace App\Billing;

use RuntimeException;

function pay()
{
    try {
        charge();
    } catch (Exception $e) { // want "`Exception` here names a class of the current namespace"
        return false;
    } catch (RuntimeException $e) {
        return false;
    } catch (\Throwable $e) {
        return false;
    }
}
"#,
    );
}

#[test]
fn throw_in_finally() {
    example(
        "throw-in-finally",
        r#"<?php
function run($job)
{
    try {
        $job->run();
    } finally {
        if (!$job->cleanup()) {
            throw new CleanupFailed('cleanup'); // want "an exception thrown here replaces the one leaving the `try`"
        }
    }
}
"#,
    );
}
