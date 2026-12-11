//! Request input of Laravel applications: the fields its request reads as properties, the
//! `request()` helper and `Request` facade, and the sinks of the framework.

mod common;

use common::example;

#[test]
fn request_properties_are_input_in_laravel_code() {
    example(
        "sql-from-request",
        r#"<?php
namespace App\Http\Controllers;

use App\Http\Requests\DeleteSongRequest;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class SongController
{
    public function destroy(Request $request)
    {
        DB::statement("DELETE FROM songs WHERE id = {$request->id}"); // want "request input from `$request->id` reaches the SQL query"
        DB::statement('DELETE FROM songs WHERE id = ?', [$request->id]);
        return DB::select('SELECT * FROM songs WHERE title = ' . $request->title); // want "request input from `$request->title` reaches the SQL query"
    }

    public function purge(DeleteSongRequest $request)
    {
        // A form request validates its fields with rules in another file.
        $ids = $request->ids;
        DB::unprepared("DELETE FROM songs WHERE id IN ($ids)");
        DB::unprepared("DELETE FROM songs WHERE id IN ({$request->input('ids')})"); // want "request input from `$request->input('ids')` reaches the SQL query"
    }

    public function validated(Request $request)
    {
        $request->validate(['year' => 'required|integer', 'sort' => ['required', Rule::in(['title', 'year'])], 'q' => 'required|string']);
        DB::select("SELECT * FROM songs WHERE year = {$request->year} ORDER BY {$request->input('sort')}");
        DB::select("SELECT * FROM songs WHERE title = '{$request->q}'"); // want "request input from `$request->q` reaches the SQL query"
    }

    public function bags(Request $request)
    {
        // The properties of the request itself are not fields.
        return DB::select('SELECT ' . $request->query . ' FROM songs');
    }

    public function closure()
    {
        return fn (Request $request) => DB::select("SELECT * FROM t WHERE a = '$request->a'"); // want "request input from `$request->a` reaches the SQL query"
    }

    public function helper()
    {
        DB::select('SELECT * FROM t WHERE a = ' . request('a')); // want "request input from `request('a')` reaches the SQL query"
        DB::select('SELECT * FROM t WHERE a = ' . request()->a); // want "request input from `request()->a` reaches the SQL query"
        DB::connection('legacy')->select('SELECT * FROM t WHERE a = ' . request('a')); // want "request input from `request('a')` reaches the SQL query"
    }

    public function builder(Request $request)
    {
        // The query builder quotes columns and binds values.
        DB::table('songs')->select($request->input('column'))->get();
        DB::table('songs')->where('id', $request->id)->update(['title' => $request->title]);
        DB::table('songs')->delete($request->id);
        Mail::raw('Hello ' . $request->name, fn ($m) => $m->to('a@example.com'));
    }

    public function other($request, Song $song)
    {
        // Untyped, or not a request: the properties are its own.
        DB::select('SELECT * FROM t WHERE a = ' . $request->a);
        DB::select('SELECT * FROM t WHERE a = ' . $song->title);
    }
}
"#,
    );
}

#[test]
fn the_request_facade_is_input() {
    example(
        "sql-from-request",
        r#"<?php
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Request;

function search()
{
    return DB::select('SELECT * FROM t WHERE a = ' . Request::input('a')); // want "request input from `Request::input('a')` reaches the SQL query"
}
"#,
    );
}

#[test]
fn request_properties_need_laravel() {
    example(
        "sql-from-request",
        r"<?php
namespace Acme\Api;

class Client
{
    public function send(Request $request, $db)
    {
        return $db->query('SELECT * FROM t WHERE a = ' . $request->name);
    }
}
",
    );
}

#[test]
fn laravel_commands_from_request() {
    example(
        "command-from-request",
        r#"<?php
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Process;
use Illuminate\Support\Facades\Route;

Route::post('ping', function (Request $request) {
    exec('ping -c 1 ' . $request->host, $out); // want "request input from `$request->host` reaches the shell command"
    Process::run('ping -c 1 ' . $request->host); // want "request input from `$request->host` reaches the shell command"
    Process::timeout(10)->run("ping -c 1 {$request->input('host')}"); // want "request input from `$request->input('host')` reaches the shell command"
    Process::run(['ping', '-c', '1', $request->host]);
    Process::run('ping -c 1 ' . escapeshellarg($request->host));
    return shell_exec(request('cmd')); // want "request input from `request('cmd')` reaches the shell command"
});
"#,
    );
}

#[test]
fn laravel_urls_from_request() {
    example(
        "fetch-url-from-request",
        r#"<?php
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Http;

function preview(Request $request)
{
    $a = Http::get($request->url); // want "request input from `$request->url` reaches the URL the server fetches"
    $b = Http::withToken('t')->timeout(5)->get($request->input('url')); // want "request input from `$request->input('url')` reaches the URL the server fetches"
    $c = Http::withToken('t')->get('https://api.example.com/items', ['q' => $request->q]);
    $d = Http::get("https://api.example.com/items/{$request->id}");
    $e = Http::get(config('services.api') . '/items/' . $request->id);
    $h = Http::get(config('services.api') . $request->path); // want "request input from `$request->path` reaches the URL the server fetches"
    $f = Http::get('https://' . $request->host . '/status'); // want "request input from `$request->host` reaches the URL the server fetches"
    $g = Http::post("http://{$request->input('host')}/hook"); // want "request input from `$request->input('host')` reaches the URL the server fetches"
    return [$a, $b, $c, $d, $e, $f, $g];
}
"#,
    );
}

/// A URL whose host resolves to an address that `filter_var` found public may be fetched;
/// a check of another value, or one that does not leave, checks nothing.
#[test]
fn urls_whose_host_was_checked_to_be_public() {
    example(
        "fetch-url-from-request",
        r#"<?php
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Http;

function hook(Request $request)
{
    $url = $request->input('webhook_url');
    $ip = gethostbyname(parse_url($url, PHP_URL_HOST) ?? '');
    if (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE) === false) {
        abort(400);
    }
    return Http::post($url, ['ping' => true])->status();
}

function inline(Request $request)
{
    $url = $request->input('webhook_url');
    if (!filter_var(gethostbyname(parse_url($url, PHP_URL_HOST)), FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE)) {
        abort(400);
    }
    return Http::get($url)->body();
}

function any_ip(Request $request)
{
    $url = $request->input('webhook_url');
    $ip = gethostbyname(parse_url($url, PHP_URL_HOST));
    if (filter_var($ip, FILTER_VALIDATE_IP) === false) {
        abort(400);
    }
    return Http::get($url)->body(); // want "request input from `$request->input('webhook_url')` reaches the URL the server fetches"
}

function other(Request $request)
{
    $url = $request->input('webhook_url');
    $ip = gethostbyname(parse_url($request->input('other'), PHP_URL_HOST));
    if (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE) === false) {
        abort(400);
    }
    return Http::get($url)->body(); // want "request input from `$request->input('webhook_url')` reaches the URL the server fetches"
}
"#,
    );
}

#[test]
fn laravel_paths_from_request() {
    example(
        "path-from-request",
        r#"<?php
use Illuminate\Http\Request;

function export(Request $request)
{
    $a = file_get_contents($request->url); // want "request input from `$request->url` reaches the file path or URL"
    $b = file_get_contents(storage_path('exports/' . $request->input('file'))); // want "request input from `$request->input('file')` reaches the file path or URL"
    $c = file_get_contents(storage_path('exports/' . basename($request->input('file'))));
    return response()->download(storage_path('exports/' . $request->input('file'))); // want "request input from `$request->input('file')` reaches the file path or URL"
}

function report()
{
    return response()->file(storage_path('reports/summary.pdf'));
}
"#,
    );
}

#[test]
fn laravel_includes_from_request() {
    example(
        "include-from-request",
        r#"<?php
use Illuminate\Http\Request;

function plugin(Request $request)
{
    include base_path('plugins/' . $request->input('name') . '.php'); // want "request input from `$request->input('name')` reaches the included file"
    include base_path('plugins/core.php');
}
"#,
    );
}

#[test]
fn mass_assignment_of_all_but_some_fields() {
    example(
        "mass-assignment-from-request",
        r#"<?php
function update($request, $user)
{
    $user->forceFill($request->except('_token'))->save(); // want "`forcefill` receives every field of the request"
    $user->fill($request->except(['_token', 'is_admin'])); // want "`fill` receives every field of the request"
    $user->fill($request->only(['name', 'email']));
}
"#,
    );
}

#[test]
fn password_compared_as_text() {
    example(
        "password-compared-as-text",
        r#"<?php
use Illuminate\Http\Request;

function login(Request $request, $user, $db)
{
    if ($user->password == $request->input('password')) { // want "a password from the request is compared as text"
        return true;
    }
    $row = $db->fetch();
    if ($row['passwd'] !== $_POST['pass']) { // want "a password from the request is compared as text"
        return false;
    }
    if ($request->password !== $request->password_confirmation) {
        return false;
    }
    if (strlen($request->password) < $user->password_min_length) {
        return false;
    }
    return Hash::check($request->input('password'), $user->password);
}
"#,
    );
}

#[test]
fn blade_raw_echo_of_request() {
    use tx0_rule::testing::{Setup, check_example_as};
    let pack = tx0_php_rules::pack_with(Vec::new());
    let rule = common::rule("blade-raw-echo-of-request");
    let text = r#"<h1>Hello {!! request('name') !!}</h1> // want "request input is printed without escaping"
<p>{!! $request->input('q') !!}</p> // want "request input is printed without escaping"
<p>{!! old('bio') !!}</p> // want "request input is printed without escaping"
<p>{{ request('name') }}</p>
<p>{!! e(request('name')) !!}</p>
<p>{!! $post->body_html !!}</p>
<p>{!! nl2br(e($comment)) !!}</p>
<p>{!! 'Results for ' . nl2br(request('q') ?? '') !!}</p> // want "request input is printed without escaping"
<div>{!! request()->user()->twoFactorQrCodeSvg() !!}</div>
<script>var rules = {!! json_encode(old('rules')) !!};</script>
<div>{!! $paginator->appends(request()->except(['page']))->links() !!}</div>
"#;
    check_example_as(
        &pack,
        rule.as_ref(),
        text,
        &Setup { path: "resources/views/hello.blade.php", ..Setup::default() },
    );
    let plain = "<p>{!! request('name') !!}</p>\n";
    assert!(tx0_rule::testing::run(&pack, rule.as_ref(), plain).findings.is_empty(), "only Blade files");
}

#[test]
fn redirects_after_a_url_of_the_application() {
    example(
        "redirect-from-request",
        r#"<?php
use Illuminate\Http\Request;

function back(Request $request)
{
    if ($request->has('a')) {
        // `route('index')` ends without a slash: `@evil.example` changes the host.
        return redirect(route('index') . $request->input('_from')); // want "request input from `$request->input('_from')` reaches the redirect"
    }
    $from = $request->input('_from');
    if ($request->has('b')) {
        return redirect(route('index') . $from); // want "request input from `$request->input('_from')` reaches the redirect"
    }
    if ($request->has('c')) {
        return redirect(route('index') . '/' . $from);
    }
    if ($request->has('d')) {
        return redirect(url('/') . '?return=' . $from);
    }
    return redirect('/' . $from); // want "request input from `$request->input('_from')` reaches the redirect"
}
"#,
    );
}
