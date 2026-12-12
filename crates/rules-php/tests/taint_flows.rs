mod common;

use common::project_example;

#[test]
fn sql_query_from_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "public/users.php",
                r#"<?php
require __DIR__ . '/../lib/db.php';

$name = $_GET['name'];
echo find_user($name); // want "input reaches the text of an SQL query through `query`"
echo find_page(intval($_GET['page']));
"#,
            ),
            (
                "lib/db.php",
                r#"<?php
function connection() {
    return new PDO('sqlite:app.db');
}

function find_user($name) {
    return connection()->query("SELECT * FROM users WHERE name = '" . $name . "'")->fetchAll();
}

function find_page($page) {
    return connection()->query("SELECT * FROM users LIMIT 20 OFFSET " . $page)->fetchAll();
}
"#,
            ),
        ],
    );
}

#[test]
fn request_value_in_command() {
    project_example(
        "request-value-in-command",
        &[
            (
                "app/Http/Controllers/PingController.php",
                r#"<?php
namespace App\Http\Controllers;

use App\Support\Shell;
use Illuminate\Http\Request;

class PingController
{
    public function ping(Request $request)
    {
        $host = $request->input('host');
        return Shell::run('ping -c 1 ' . $host); // want "input reaches a command through `system`"
    }

    public function safe(Request $request)
    {
        return Shell::run('ping -c 1 ' . escapeshellarg($request->input('host')));
    }
}
"#,
            ),
            (
                "app/Support/Shell.php",
                r"<?php
namespace App\Support;

class Shell
{
    public static function run($command)
    {
        return system($command);
    }
}
",
            ),
        ],
    );
}

#[test]
fn open_redirect() {
    project_example(
        "open-redirect",
        &[
            (
                "login.php",
                r#"<?php
include 'helpers.php';

go_back($_GET['next']); // want "input reaches a redirect target through `header`"
go_back('/home');
"#,
            ),
            (
                "helpers.php",
                r"<?php
function go_back($url) {
    header('Location: ' . $url);
    exit;
}
",
            ),
        ],
    );
}

#[test]
fn request_value_in_page() {
    project_example(
        "request-value-in-page",
        &[
            (
                "search.php",
                r#"<?php
require 'view.php';

render_title($_GET['q']); // want "input reaches an HTML response through `echo`"
render_title(htmlspecialchars($_GET['q']));
"#,
            ),
            (
                "view.php",
                r#"<?php
function render_title($title) {
    echo "<h1>$title</h1>";
}
"#,
            ),
        ],
    );
}

/// `query` of an object the code made with `new` of a class that is no database client,
/// as the `WP_Term_Query` class of `WordPress`, takes arguments, not SQL; `PDO` and `mysqli` still do.
#[test]
fn sql_query_from_request_on_constructed_objects() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "public/terms.php",
                r#"<?php
require __DIR__ . '/../lib/terms.php';

echo count(get_terms(array('search' => $_GET['s'])));
echo count(run_sql($_GET['q'])); // want "input reaches the text of an SQL query through `pdo.query`"
echo count(run_mysqli($_GET['q'])); // want "input reaches the text of an SQL query through `mysqli.query`"
"#,
            ),
            (
                "lib/terms.php",
                r"<?php
function get_terms($args = array()) {
    $term_query = new WP_Term_Query();
    return $term_query->query($args);
}

function run_sql($text) {
    $pdo = new PDO('sqlite:app.db');
    return $pdo->query($text)->fetchAll();
}

function run_mysqli($text) {
    $db = new mysqli('localhost', 'app', 'secret', 'app');
    return $db->query($text);
}
",
            ),
        ],
    );
}
