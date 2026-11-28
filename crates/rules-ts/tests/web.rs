mod common;

use common::{example, example_tsx};

#[test]
fn data_attribute_via_get_attribute() {
    example(
        "data-attribute-via-get-attribute",
        r#"
export function id(el: HTMLElement) {
  return el.getAttribute("data-user-id"); // want "`data-user-id` is available as a property of `dataset`"
}
"#,
    );
}

#[test]
fn remove_through_parent() {
    example(
        "remove-through-parent",
        r#"
export function drop(el: HTMLElement) {
  el.parentNode?.removeChild(el); // want "`remove()` detaches the node"
}
"#,
    );
}

#[test]
fn legacy_dom_insertion() {
    example(
        "legacy-dom-insertion",
        r#"
export function add(list: HTMLElement, item: HTMLElement) {
  list.appendChild(item); // want "`appendChild` is the older form of `append`"
  list.append(item);
}
"#,
    );
}

#[test]
fn file_reader_for_blob() {
    example(
        "file-reader-for-blob",
        r#"
export function read(file: File, done: (s: string) => void) {
  const reader = new FileReader(); // want "`blob.text()` or `blob.arrayBuffer()` read the blob"
  reader.onload = () => done(String(reader.result));
  reader.readAsText(file);
}
"#,
    );
}

#[test]
fn legacy_browser_sql_store() {
    example(
        "legacy-browser-sql-store",
        r#"
declare function openDatabase(n: string, v: string, d: string, s: number): unknown;
export const db = openDatabase("app", "1.0", "App", 1024); // want "Web SQL is removed from browsers"
"#,
    );
}

#[test]
fn get_request_with_body() {
    example(
        "get-request-with-body",
        r#"
export function search(q: string) {
  return fetch("/search", { body: JSON.stringify({ q }) }); // want "a GET request cannot have a body"
}
export function save(q: string) {
  return fetch("/save", { method: "POST", body: q });
}
"#,
    );
}

#[test]
fn asks_device_permission() {
    example(
        "asks-device-permission",
        r#"
export function locate(done: (p: GeolocationPosition) => void) {
  navigator.geolocation.getCurrentPosition(done); // want "this asks for the user's location"
}
"#,
    );
}

#[test]
fn cdn_asset_without_hash() {
    example_tsx(
        "cdn-asset-without-hash",
        r#"
export const Lib = () => <script src="https://cdn.example.com/lib.js" />; // want "this loads code from another site"
export const Local = () => <script src="/local.js" />;
"#,
    );
}

#[test]
fn public_temp_path() {
    example(
        "public-temp-path",
        r#"
import * as fs from "node:fs";
export function save(data: string) {
  fs.writeFileSync("/tmp/report.txt", data); // want "is a fixed name in a directory that every user can write"
}
"#,
    );
}

#[test]
fn bare_program_name() {
    example(
        "bare-program-name",
        r#"
import { execSync } from "node:child_process";
export const status = execSync("git status"); // want "`git` is looked up on `PATH`"
export const ls = execSync("/bin/ls");
"#,
    );
}

#[test]
fn secret_logged() {
    example(
        "secret-logged",
        r#"
export function login(user: string, password: string) {
  console.log("login", user, password); // want "`password` holds a secret"
  console.log("login", user);
}
"#,
    );
}

#[test]
fn template_autoescape_off() {
    example(
        "template-autoescape-off",
        r#"
declare const nunjucks: any;
nunjucks.configure("views", { autoescape: false }); // want "this template engine inserts values without escaping HTML"
nunjucks.configure("views", { autoescape: true });
"#,
    );
}

#[test]
fn template_compiled_from_variable() {
    example(
        "template-compiled-from-variable",
        r#"
declare const Handlebars: any;
export function greet(name: string) {
  return Handlebars.compile(`<p>Hello ${name}</p>`)({}); // want "this template is built from values"
}
export const page = Handlebars.compile("<p>Hello {{name}}</p>");
"#,
    );
}

#[test]
fn debug_error_handler() {
    example(
        "debug-error-handler",
        r#"
import express from "express";
import errorhandler from "errorhandler";
const app = express();
app.use(errorhandler()); // want "this error handler sends stack traces to clients"
if (process.env.NODE_ENV === "development") {
  app.use(errorhandler());
}
"#,
    );
}

#[test]
fn large_request_body_limit() {
    example(
        "large-request-body-limit",
        r#"
import express from "express";
const app = express();
app.use(express.json({ limit: "50mb" })); // want "this accepts request bodies larger than 10 MB"
app.use(express.json({ limit: "1mb" }));
"#,
    );
}

#[test]
fn upload_without_size_limit() {
    example(
        "upload-without-size-limit",
        r#"
import multer from "multer";
export const upload = multer({ dest: "uploads/" }); // want "this upload handler has no limit on file size"
export const small = multer({ dest: "uploads/", limits: { fileSize: 1000000 } });
"#,
    );
}

#[test]
fn unsafe_referrer_policy() {
    example(
        "unsafe-referrer-policy",
        r#"
declare const helmet: any;
declare const res: any;
export const policy = helmet.referrerPolicy({ policy: "unsafe-url" }); // want "this referrer policy sends full URLs"
res.setHeader("Referrer-Policy", "no-referrer-when-downgrade"); // want "this referrer policy sends full URLs"
export const safe = helmet.referrerPolicy({ policy: "same-origin" });
"#,
    );
}

#[test]
fn proxy_forwards_client_ip() {
    example(
        "proxy-forwards-client-ip",
        r#"
declare function createProxyMiddleware(o: object): unknown;
export const api = createProxyMiddleware({ target: "https://api.example.com", xfwd: true }); // want "this proxy forwards the client's IP address"
"#,
    );
}

#[test]
fn session_before_static() {
    example(
        "session-before-static",
        r#"
import express from "express";
import session from "express-session";
const app = express();
app.use(session({ secret: process.env.SECRET ?? "" }));
app.use(express.static("public")); // want "static files are served after the session middleware"
"#,
    );
}

#[test]
fn mnemonic_phrase_literal() {
    example(
        "mnemonic-phrase-literal",
        r#"
export const mnemonic = "abandon ability able about above absent absorb abstract absurd abuse access accident"; // want "this looks like a wallet recovery phrase"
export const title = "a short sentence";
"#,
    );
}

#[test]
fn absolute_import_path() {
    example(
        "absolute-import-path",
        r#"
import { format } from "/Users/ana/project/src/format"; // want "is a path on one machine"
import { parse } from "./parse";
export const both = [format, parse];
"#,
    );
}

#[test]
fn obsolete_node_call() {
    example(
        "obsolete-node-call",
        r#"
export const zeroed = new Buffer(16); // want "`Buffer()` is deprecated"
export const safe = Buffer.alloc(16);
"#,
    );
}

#[test]
fn polyfill_import() {
    example(
        "polyfill-import",
        r#"
import "core-js/stable"; // want "`core-js/stable` adds features"
import "./setup";
"#,
    );
}
