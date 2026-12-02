//! The rules about loops, assignments and variables whose effect is lost or never ends.

mod common;

use common::example;

#[test]
fn infinite_loop() {
    example(
        "infinite-loop",
        r#"<?php
function poll($queue)
{
    while (true) { // want "this loop never ends"
        $queue->tick();
    }
}

function read($queue)
{
    while (true) {
        $job = $queue->pop();
        if ($job === null) {
            break;
        }
        foreach ($job->parts as $part) {
            if ($part) {
                break;
            }
        }
    }
    for (;;) {
        if ($queue->done()) {
            return;
        }
    }
}
"#,
    );
}

#[test]
fn loop_runs_once() {
    example(
        "loop-runs-once",
        r#"<?php
function first($rows)
{
    while ($row = next($rows)) { // want "this loop runs at most once"
        process($row);
        return $row;
    }
    while ($row = next($rows)) {
        if ($row) {
            continue;
        }
        break;
    }
    foreach ($rows as $row) {
        return $row;
    }
    return null;
}
"#,
    );
}

#[test]
fn loop_condition_never_changes() {
    example(
        "loop-condition-never-changes",
        r#"<?php
function count_up($n)
{
    $i = 0;
    while ($i < $n) { // want "the loop body never changes what its condition reads"
        echo $i;
    }
    $j = 0;
    while ($j < $n) {
        $j++;
    }
    $k = 0;
    while ($k < $n) {
        if (stop()) {
            break;
        }
    }
    while ($more) {
        $more = fetch();
    }
}

function drain(array $processes, array $queue, array $seen)
{
    while ($processes) {
        foreach ($processes as $i => $process) {
            if ($process->done()) {
                unset($processes[$i]);
            }
        }
    }
    while ($queue) {
        handle(array_pop($queue));
    }
    while (count($seen) < 3) {
        $seen[] = next_item();
    }
    while ($seen) { // want "the loop body never changes what its condition reads"
        echo $seen[0];
    }
    $day = new DateTime('2026-01-01');
    $end = new DateTime('2026-02-01');
    while ($day < $end) {
        $day->modify('+1 day');
    }
}
"#,
    );
}

#[test]
fn for_counter_modified_in_body() {
    example(
        "for-counter-modified-in-body",
        r#"<?php
for ($i = 0; $i < count($a); $i++) {
    if ($a[$i] === '\\') {
        $i++; // want "the loop counter `$i` is changed in the body"
    }
}
for ($j = 0; $j < 10; $j++) {
    $k = $j;
}
"#,
    );
}

#[test]
fn foreach_reference_reused() {
    example(
        "foreach-reference-reused",
        r#"<?php
function double($items)
{
    foreach ($items as &$item) {
        $item *= 2;
    }
    foreach ($items as $item) { // want "`$item` is still a reference from an earlier loop"
        echo $item;
    }
    foreach ($items as &$value) {
        $value += 1;
    }
    unset($value);
    foreach ($items as $value) {
        echo $value;
    }
    return $items;
}
"#,
    );
}

#[test]
fn overwritten_assignment() {
    example(
        "overwritten-assignment",
        r#"<?php
function names($a, $b)
{
    $name = trim($a);
    $name = trim($b); // want "`$name` is assigned again before its value is used"
    $title = trim($a);
    $title = ucfirst($title);
    $list = [];
    $list = load();
    return [$name, $title, $list];
}
"#,
    );
}

#[test]
fn postfix_self_assignment() {
    example(
        "postfix-self-assignment",
        r#"<?php
$i = $i++; // want "the variable gets its old value back"
$j = $i++;
$i++;
"#,
    );
}

#[test]
fn assignment_in_condition() {
    example(
        "assignment-in-condition",
        r#"<?php
if ($user = find($id)) { // want "a variable is assigned inside this condition"
    echo $user;
}
while ($row = fetch()) {
    echo $row;
}
if ($user == find($id)) {
    echo 1;
}
"#,
    );
}

#[test]
fn array_merge_in_loop() {
    example(
        "array-merge-in-loop",
        r#"<?php
$all = [];
foreach ($pages as $page) {
    $all = array_merge($all, $page->rows()); // want "`array_merge` copies the whole array on every iteration"
}
$parts = [];
foreach ($pages as $page) {
    $parts[] = $page->rows();
}
$all = array_merge($all, ...$parts);
"#,
    );
}

#[test]
fn query_in_loop() {
    example(
        "query-in-loop",
        r#"<?php
function load($wpdb, $ids)
{
    $rows = [];
    foreach ($ids as $id) {
        $rows[] = $wpdb->get_row($wpdb->prepare('SELECT * FROM t WHERE id = %d', $id)); // want "this query runs once per loop iteration"
    }
    $all = $wpdb->get_results('SELECT * FROM t');
    return [$rows, $all];
}
"#,
    );
}
