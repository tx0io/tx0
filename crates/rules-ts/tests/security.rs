//! Security patterns that show in the syntax: weak cryptography, disabled protections,
//! secrets in the source and markup or statements built from values.

mod common;

use common::example;
use tx0_ts::Dialect;

/// Checks a rule on an annotated example in TSX, for examples with JSX.
fn tsx_example(name: &str, text: &str) {
    assert!(tx0_ts::parse(text.as_bytes(), Dialect::TSX).errors().is_empty(), "the example is not valid TSX");
    let setup = tx0_rule::testing::Setup { path: "a.tsx", ..tx0_rule::testing::Setup::default() };
    common::example_in(name, Dialect::TSX, &setup, &[], text);
}

#[test]
fn hostname_check_disabled() {
    example(
        "hostname-check-disabled",
        r#"
import tls from "tls";
export function connect(host: string) {
  const a = tls.connect({ host, checkServerIdentity: () => undefined }); // want "accepts a certificate for any host"
  const b = tls.connect({ host, checkServerIdentity: function () {} }); // want "accepts a certificate for any host"
  const c = tls.connect({ host, checkServerIdentity: (name, cert) => tls.checkServerIdentity(name, cert) });
  return [a, b, c];
}
"#,
    );
}

#[test]
fn weak_tls_version() {
    example(
        "weak-tls-version",
        r#"
import tls from "tls";
export const a = tls.createSecureContext({ minVersion: "TLSv1" }); // want "`TLSv1` allows a protocol version"
export const b = tls.createSecureContext({ secureProtocol: "SSLv3_method" }); // want "`SSLv3_method` allows"
export const c = tls.createSecureContext({ minVersion: "TLSv1.2" });
"#,
    );
}

#[test]
fn weak_key_size() {
    example(
        "weak-key-size",
        r#"
import { generateKeyPairSync } from "crypto";
export const weak = generateKeyPairSync("rsa", { modulusLength: 1024 }); // want "a key of 1024 bits is too short"
export const strong = generateKeyPairSync("rsa", { modulusLength: 4096 });
export const curve = generateKeyPairSync("ec", { namedCurve: "P-256" });
"#,
    );
}

#[test]
fn private_key_literal() {
    example(
        "private-key-literal",
        r#"
export const key = "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEAu1SU1LfVLPHCozMxH2Mo4lgOEePzNm0tRgeLezV6ffAt0gunVTLw\n-----END RSA PRIVATE KEY-----"; // want "contains a private key"
export const header = "-----BEGIN PRIVATE KEY-----";
export const certificate = "-----BEGIN CERTIFICATE-----\nMIIEowIBAAKCAQEAu1SU1LfVLPHCozMxH2Mo4lgOEePzNm0tRgeLezV6ffAt0gunVTLw\n-----END CERTIFICATE-----";
"#,
    );
}

#[test]
fn message_origin_unchecked() {
    example(
        "message-origin-unchecked",
        r#"
export function listen(handle: (data: unknown) => void) {
  window.addEventListener("message", (event) => { // want "never checks `event.origin`"
    handle(event.data);
  });
  window.addEventListener("message", (event) => {
    if (event.origin !== "https://app.example.org") return;
    handle(event.data);
  });
  window.onmessage = function (event) { // want "never checks `event.origin`"
    handle(event.data);
  };
  self.addEventListener("message", (event) => handle(event.data));
}
"#,
    );
}

#[test]
fn cookie_without_secure() {
    example(
        "cookie-without-secure",
        r#"
export function setCookies(res: { cookie(n: string, v: string, o?: object): void }, options: object) {
  res.cookie("session", "abc", { httpOnly: true }); // want "do not set `secure: true`"
  res.cookie("session", "abc", { secure: false }); // want "`secure: false` lets the cookie travel"
  res.cookie("session", "abc", { secure: true, httpOnly: true });
  res.cookie("session", "abc", { ...options });
  res.cookie("theme", "dark");
  document.cookie = "theme=dark; path=/"; // want "set without `Secure`"
  document.cookie = "theme=dark; path=/; Secure";
}
"#,
    );
}

#[test]
fn cookie_without_http_only() {
    example(
        "cookie-without-http-only",
        r#"
export const sessionOptions = { cookie: { httpOnly: false, secure: true } }; // want "lets every script in the page read"
export const fine = { cookie: { httpOnly: true } };
"#,
    );
}

#[test]
fn cleartext_request() {
    example(
        "cleartext-request",
        r#"
import axios from "axios";
export async function load(path: string) {
  await fetch("http://api.weather.io/v1/today"); // want "`http://api.weather.io` is reached without encryption"
  await axios.get(`http://cdn.shop.io/${path}`); // want "`http://cdn.shop.io` is reached without encryption"
  const socket = new WebSocket("ws://live.chat.io/feed"); // want "`ws://live.chat.io` is reached without encryption"
  await fetch("https://api.weather.io/v1/today");
  await fetch("http://localhost:3000/api");
  await fetch("http://127.0.0.1/api");
  await fetch("http://example.com/docs");
  const xhr = new XMLHttpRequest();
  xhr.open("GET", "http://legacy.bank.io/rates"); // want "`http://legacy.bank.io` is reached"
  return socket;
}
"#,
    );
}

#[test]
fn cors_any_origin() {
    example(
        "cors-any-origin",
        r#"
import cors from "cors";
export function setup(app: { use(m: unknown): void }, res: { setHeader(n: string, v: string): void }) {
  app.use(cors({ origin: "*" })); // want "lets every website read the responses"
  app.use(cors({ origin: "https://app.example.org" }));
  res.setHeader("Access-Control-Allow-Origin", "*"); // want "lets every website read the responses"
  res.setHeader("Access-Control-Allow-Origin", "https://app.example.org");
  return { headers: { "Access-Control-Allow-Origin": "*" } }; // want "lets every website read the responses"
}
"#,
    );
}

#[test]
fn jwt_none_algorithm() {
    example(
        "jwt-none-algorithm",
        r#"
import jwt from "jsonwebtoken";
export function tokens(payload: object, token: string, key: string) {
  const a = jwt.sign(payload, key, { algorithm: "none" }); // want "the algorithm `none` means"
  const b = jwt.verify(token, key, { algorithms: ["HS256", "none"] }); // want "the algorithm `none` means"
  const c = jwt.sign(payload, key, { algorithm: "RS256" });
  return [a, b, c];
}
"#,
    );
}

#[test]
fn xml_external_entities() {
    example(
        "xml-external-entities",
        r#"
import libxmljs from "libxmljs";
export function parse(xml: string) {
  const a = libxmljs.parseXmlString(xml, { noent: true }); // want "expands external entities"
  const b = libxmljs.parseXmlString(xml, { noent: false });
  return [a, b];
}
"#,
    );
}

#[test]
fn sanitizer_bypass() {
    example(
        "sanitizer-bypass",
        r#"
import { DomSanitizer } from "@angular/platform-browser";

export class Widget {
  constructor(private readonly sanitizer: DomSanitizer) {}
  render(html: string) {
    const a = this.sanitizer.bypassSecurityTrustHtml(html); // want "skips Angular's sanitizer"
    const b = this.sanitizer.bypassSecurityTrustHtml("<b>fixed</b>");
    return [a, b];
  }
}
"#,
    );
}

#[test]
fn csp_unsafe_source() {
    example(
        "csp-unsafe-source",
        r#"
import helmet from "helmet";
export const policy = helmet({
  contentSecurityPolicy: {
    directives: {
      scriptSrc: ["'self'", "'unsafe-inline'"], // want "'unsafe-inline' allows the script"
      styleSrc: ["'self'", "'unsafe-inline'"],
    },
  },
});
export const headers = { "Content-Security-Policy": "default-src 'self'; script-src 'self' 'unsafe-eval'" }; // want "this policy allows `eval`"
"#,
    );
}

#[test]
fn security_header_disabled() {
    example(
        "security-header-disabled",
        r#"
import helmet from "helmet";
export const a = helmet({ contentSecurityPolicy: false, hsts: true }); // want "turning off `contentSecurityPolicy`"
export const b = helmet({ frameguard: { action: "deny" } });
"#,
    );
}

#[test]
fn dotfiles_served() {
    example(
        "dotfiles-served",
        r#"
import express from "express";
export const a = express.static("public", { dotfiles: "allow" }); // want "`.env` and `.git` can be downloaded"
export const b = express.static("public", { dotfiles: "ignore" });
"#,
    );
}

#[test]
fn broken_hash_function() {
    example(
        "broken-hash-function",
        r#"
import crypto from "crypto";
export function digests(data: string, key: string) {
  const a = crypto.createHash("md5").update(data).digest("hex"); // want "`md5` has known collision attacks"
  const b = crypto.createHmac("SHA1", key); // want "`SHA1` has known collision attacks"
  const c = crypto.createHash("sha256");
  const d = globalThis.crypto.subtle.digest("SHA-1", new Uint8Array()); // want "`SHA-1` has known collision attacks"
  const e = hash.digest("sha1");
  return [a, b, c, d, e];
}
declare const hash: { digest(name: string): string };
"#,
    );
}

#[test]
fn broken_cipher() {
    example(
        "broken-cipher",
        r#"
import { createCipheriv, createDecipheriv } from "crypto";
export function ciphers(key: Buffer, iv: Buffer) {
  const a = createCipheriv("des-ede3-cbc", key, iv); // want "`des-ede3-cbc` does not keep data confidential"
  const b = createDecipheriv("aes-128-ecb", key, null); // want "`aes-128-ecb` does not keep data confidential"
  const c = createCipheriv("rc4", key, ""); // want "`rc4` does not keep data confidential"
  const d = createCipheriv("aes-256-gcm", key, iv);
  const e = createCipheriv("bf-cbc", key, iv); // want "`bf-cbc` does not keep data confidential"
  return [a, b, c, d, e];
}
"#,
    );
}

#[test]
fn cipher_without_iv() {
    example(
        "cipher-without-iv",
        r#"
import * as crypto from "crypto";
export function encrypt(password: string) {
  const a = crypto.createCipher("aes-256-cbc", password); // want "derived from the password without salt"
  const b = other.createCipher("x", password);
  return [a, b];
}
declare const other: { createCipher(a: string, b: string): unknown };
"#,
    );
}

#[test]
fn tls_verification_disabled() {
    example(
        "tls-verification-disabled",
        r#"
import https from "https";
export function connect() {
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0"; // want "turns off certificate verification"
  const agent = new https.Agent({ rejectUnauthorized: false }); // want "accepts any certificate"
  const safe = new https.Agent({ rejectUnauthorized: true });
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "1";
  return [agent, safe];
}
"#,
    );
}

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"
export const dbPassword = "s3cr3t-Pa55"; // want "looks like a secret"
export const config = {
  apiKey: "AKIA4F7X9Q2LMN8B", // want "looks like a secret"
  passwordLabel: "Password",
  clientSecret: "",
  secretName: "prod-db",
  password: process.env.DB_PASSWORD,
  ACCESS_KEY: "sandbox.allowDevToolAccess",
};
export function login(user: { password: string }) {
  if (user.password === "hunter2!") { // want "looks like a secret"
    return true;
  }
  const authToken = "${TOKEN}";
  const placeholder = { password: "your-password-here" };
  const env = { password: "DB_PASSWORD" };
  return [authToken, placeholder, env];
}
"#,
    );
}

#[test]
fn post_message_any_origin() {
    example(
        "post-message-any-origin",
        r#"
export function send(frame: Window, worker: Worker, data: unknown) {
  frame.postMessage(data, "*"); // want "lets any origin receive this message"
  frame.postMessage(data, "https://app.example.org");
  worker.postMessage(data, []);
}
"#,
    );
}

#[test]
fn sql_built_from_strings() {
    example(
        "sql-built-from-strings",
        r#"
export async function find(db: { query(q: string, p?: unknown[]): Promise<unknown> }, id: string, table: string) {
  await db.query(`SELECT * FROM users WHERE id = ${id}`); // want "values are written into this SQL statement"
  await db.query("DELETE FROM sessions WHERE user = '" + id + "'"); // want "values are written into this SQL statement"
  await db.query("SELECT * FROM users WHERE id = $1", [id]);
  await db.query(`select ${table}`);
  await db.query(`Hello ${id}, see the FROM field`);
  await db.query(`SELECT * FROM t LIMIT ${MAX_ROWS}`);
}
declare const MAX_ROWS: number;
declare function escapeId(name: string): string;
export async function fixed(db: { query(q: string, p?: unknown[]): Promise<unknown> }, ids: string[], table: string, page: number) {
  await db.query(`SELECT * FROM t WHERE id IN (${ids.map(() => "?").join(", ")})`, ids);
  await db.query(`SELECT * FROM ${escapeId(table)} WHERE id = ?`, [ids[0]]);
  await db.query("SELECT * FROM t LIMIT 20 OFFSET " + page * 20);
  await db.query(`SELECT * FROM t WHERE id IN (${ids.join(", ")})`); // want "values are written into this SQL statement"
}
"#,
    );
}

#[test]
fn react_raw_html() {
    tsx_example(
        "react-raw-html",
        r#"
import DOMPurify from "dompurify";
export function View(props: { html: string }) {
  const clean = escapeHtml(props.html);
  return (
    <div>
      <p dangerouslySetInnerHTML={{ __html: props.html }} /> // want "nothing here shows that it is escaped"
      <p dangerouslySetInnerHTML={{ __html: "<b>fixed</b>" }} />
      <p dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(props.html) }} />
      <p dangerouslySetInnerHTML={{ __html: safeQuote(props.html) }} />
      <p dangerouslySetInnerHTML={{ __html: esc(props.html) }} />
      <p dangerouslySetInnerHTML={{ __html: clean }} />
      <p dangerouslySetInnerHTML={{ __html: describe(props.html) }} /> // want "nothing here shows"
      <p dangerouslySetInnerHTML={{ __html: unsafeRender(props.html) }} /> // want "nothing here shows"
    </div>
  );
}
"#,
    );
}

#[test]
fn world_writable_mode() {
    example(
        "world-writable-mode",
        r#"
import fs from "fs";
export function prepare(dir: string, file: string) {
  fs.chmodSync(file, 0o777); // want "lets every user write the file"
  fs.mkdirSync(dir, { mode: 0o766, recursive: true }); // want "lets every user write the file"
  fs.writeFileSync(file, "x", { mode: "666" }); // want "lets every user write the file"
  fs.chmodSync(file, 0o755);
  fs.mkdirSync(dir, { recursive: true });
  process.umask(0); // want "`umask(0)` lets everyone write"
}
"#,
    );
}

#[test]
fn link_target_blank() {
    tsx_example(
        "link-target-blank",
        r#"
export function Links(props: { url: string }) {
  return (
    <div>
      <a href={props.url} target="_blank">out</a> // want "opens a new tab"
      <a href="https://example.org" target="_blank" rel="noopener noreferrer">ok</a>
      <a href="/local" target="_blank">local</a>
      <a href={props.url}>same tab</a>
    </div>
  );
}
"#,
    );
}

#[test]
fn digest_compared_with_equals() {
    example(
        "digest-compared-with-equals",
        r#"
import crypto, { createHmac } from "crypto";
export function valid(secret: string, body: string, signature: string) {
  const expected = createHmac("sha256", secret).update(body).digest("hex");
  if (expected === signature) { // want "this compares an HMAC signature with `===`"
    return true;
  }
  const mac = crypto.createHmac("sha256", secret);
  mac.update(body);
  if (signature != mac.digest().toString("base64")) { // want "this compares an HMAC signature with `===`"
    return false;
  }
  const checksum = crypto.createHash("sha256").update(body).digest("hex");
  const fine = checksum === signature;
  let later = createHmac("sha256", secret).digest("hex");
  later = signature;
  return fine && later === signature && crypto.timingSafeEqual(Buffer.from(expected), Buffer.from(signature));
}
"#,
    );
}

#[test]
fn digest_compared_with_equals_in_tests() {
    common::example_at(
        "digest-compared-with-equals",
        "src/webhook.test.ts",
        r#"
import { createHmac } from "crypto";
export const same = (s: string) => createHmac("sha256", "k").update("b").digest("hex") === s;
"#,
    );
}

#[test]
fn password_hashed_with_digest() {
    example(
        "password-hashed-with-digest",
        r#"
import crypto from "crypto";
export function store(user: { password: string; id: number }, password: string, salt: string, data: string) {
  const a = crypto.createHash("sha256").update(password).digest("hex"); // want "this password is hashed with a fast general-purpose hash"
  const hash = crypto.createHash("md5");
  hash.update(salt + user.password); // want "this password is hashed with a fast general-purpose hash"
  const b = crypto.createHash("sha256").update(data).digest("hex");
  const c = crypto.createHash("sha256").update(passwordHint(user.id)).digest("hex");
  const d = crypto.createHmac("sha256", salt).update(password).digest("hex");
  crypto.scrypt(password, salt, 64, () => {});
  return [a, hash.digest("hex"), b, c, d];
}
function passwordHint(id: number) {
  return String(id);
}
"#,
    );
}

#[test]
fn token_expiry_ignored() {
    example(
        "token-expiry-ignored",
        r#"
import jwt from "jsonwebtoken";
export function check(token: string, key: string, options: object) {
  const a = jwt.verify(token, key, { ignoreExpiration: true }); // want "this token is accepted however long ago it expired"
  const b = jwt.verify(token, key, { ignoreExpiration: false, clockTolerance: 30 });
  const c = jwt.verify(token, key, options);
  const d = jwt.verify(token, key);
  return [a, b, c, d];
}
"#,
    );
}

#[test]
fn token_without_expiry() {
    example(
        "token-without-expiry",
        r#"
import jwt from "jsonwebtoken";
export function issue(user: { id: string }, key: string, claims: object, options: object) {
  const a = jwt.sign({ sub: user.id }, key); // want "this token has no expiry"
  const b = jwt.sign({ sub: user.id }, key, { algorithm: "HS256" }); // want "this token has no expiry"
  jwt.sign({ sub: user.id }, key, (err: unknown, token: string) => token); // want "this token has no expiry"
  const c = jwt.sign({ sub: user.id }, key, { expiresIn: "1h" });
  const d = jwt.sign({ sub: user.id, exp: Math.floor(Date.now() / 1000) + 3600 }, key);
  const e = jwt.sign(claims, key);
  const f = jwt.sign({ ...claims }, key);
  const g = jwt.sign({ sub: user.id }, key, options);
  return [a, b, c, d, e, f, g];
}
"#,
    );
}

#[test]
fn hardcoded_jwt_secret() {
    example(
        "hardcoded-jwt-secret",
        r#"
import jwt from "jsonwebtoken";
const SECRET = "change-this-secret-key";
const FROM_ENV = process.env.JWT_SECRET;
export function tokens(payload: object, token: string) {
  const a = jwt.sign(payload, "s3cret"); // want "this token key is written in the source"
  const b = jwt.verify(token, SECRET); // want "this token key is written in the source"
  const c = jwt.sign(payload, process.env.JWT_SECRET || "dev-secret", { expiresIn: "1h" }); // want "this token key falls back to a value written in the source"
  const d = jwt.sign(payload, process.env.JWT_SECRET ?? "", { expiresIn: "1h" });
  const e = jwt.verify(token, FROM_ENV as string);
  const f = jwt.sign(payload, readKey(), { algorithm: "RS256" });
  return [a, b, c, d, e, f];
}
function readKey() {
  return String(process.env.KEY);
}
"#,
    );
}

#[test]
fn hardcoded_session_secret() {
    example(
        "hardcoded-session-secret",
        r#"
import express from "express";
import session from "express-session";
import cookieSession from "cookie-session";
const app = express();
app.use(session({ secret: "keyboard cat", resave: false })); // want "this session secret is written in the source"
app.use(session({ secret: process.env.SESSION_SECRET || "dev", resave: false })); // want "this session secret falls back to a value written in the source"
app.use(cookieSession({ name: "s", keys: ["key1", process.env.KEY2 as string] })); // want "this session secret is written in the source"
app.use(session({ secret: process.env.SESSION_SECRET as string, resave: false }));
app.use(session({ secret: [String(process.env.A)], resave: false }));
"#,
    );
}

#[test]
fn nosql_operator_from_request() {
    example(
        "nosql-operator-from-request",
        r#"
import mongoose from "mongoose";
const User = mongoose.model("User", new mongoose.Schema({ email: String }));
export async function login(req: { body: any; query: any; params: any }) {
  const a = await User.findOne({
    email: req.body.email, // want "this request value goes into the filter as it is"
    password: req.body.password, // want "this request value goes into the filter as it is"
  });
  const b = await User.find(req.query); // want "this request value goes into the filter as it is"
  const c = await User.findOne({ email: String(req.body.email) });
  const d = await User.findOne({ email: { $eq: req.body.email } });
  const e = await User.findOne({ _id: req.params.id });
  const f = [1, 2].find((x) => x === req.body.n);
  const { email, password, ...rest } = req.body;
  const g = await User.findOne({
    email, // want "this request value goes into the filter as it is"
    password: password, // want "this request value goes into the filter as it is"
  });
  const name = req.query.name;
  const h = await User.find({ name }); // want "this request value goes into the filter as it is"
  const { profile: { city } } = req.body;
  const i = await User.find({ city, rest, id: String(email) });
  return [a, b, c, d, e, f, g, h, i];
}
"#,
    );
}

#[test]
fn nosql_where_built_from_strings() {
    example(
        "nosql-where-built-from-strings",
        r#"
export function find(db: any, name: string, age: number) {
  db.collection("users").find({ $where: `this.name == '${name}'` }); // want "the JavaScript of this `$where` is built from strings"
  db.collection("users").find({ "$where": "this.age > " + age }); // want "built from strings"
  db.collection("users").find({ $where: "this.age > 18" });
  db.collection("users").find({ $where: `this.age > 18` });
  db.collection("users").find({ $where: function (this: any) { return this.age > 18; } });
  db.collection("users").find({ name, age: { $gt: age } });
  return db.collection("users").find({ $where: "this.a" + " > 1" });
}
"#,
    );
}

#[test]
fn session_cookie_without_secure() {
    example(
        "session-cookie-without-secure",
        r#"
import express from "express";
import session from "express-session";
const app = express();
const secret = process.env.SESSION_SECRET as string;
app.use(session({ secret, resave: false, saveUninitialized: false })); // want "these session options set no `cookie`"
app.use(session({ secret, cookie: { httpOnly: true, maxAge: 60000 } })); // want "this session cookie does not set `secure`"
app.use(session({ secret, cookie: { secure: false } })); // want "`secure: false` lets the session cookie travel"
app.use(session({ secret, cookie: { secure: true } }));
app.use(session({ secret, cookie: { secure: "auto" } }));
app.use(session({ secret, cookie: { secure: process.env.NODE_ENV === "production" } }));
const options = { secret, cookie: {} };
app.use(session(options));
app.use(session({ ...options }));
app.use(session({ secret, cookie: { ...options.cookie } }));
export function local(session: (o: object) => void) {
  session({ secret });
}
"#,
    );
}

#[test]
fn session_cookie_without_secure_with_require() {
    example(
        "session-cookie-without-secure",
        r#"
const session = require("express-session");
export const middleware = session({ secret: process.env.S, name: "sid" }); // want "these session options set no `cookie`"
"#,
    );
}

#[test]
fn jwt_decoded_without_verify() {
    example(
        "jwt-decoded-without-verify",
        r#"
import jwt from "jsonwebtoken";
export function currentUser(req: any) {
  const header = req.headers.authorization || "";
  const token = header.replace("Bearer ", "");
  const payload = jwt.decode(token) as { sub: string }; // want "decoded without checking its signature"
  return payload.sub;
}
export function fromCookie(req: any) {
  return jwt.decode(req.cookies.session); // want "decoded without checking its signature"
}
export function expiry(token: string) {
  return (jwt.decode(token) as { exp: number }).exp;
}
"#,
    );
}

#[test]
fn jwt_decoded_without_verify_leaves_verifying_files_alone() {
    example(
        "jwt-decoded-without-verify",
        r#"
import { decode, verify } from "jsonwebtoken";
export function user(req: any, keys: Record<string, string>) {
  const token = req.headers.authorization.split(" ")[1];
  const head = decode(token, { complete: true });
  return verify(token, keys[(head as any).header.kid]);
}
"#,
    );
}

#[test]
fn secret_in_public_env_variable() {
    example(
        "secret-in-public-env-variable",
        r#"
export const stripe = process.env.NEXT_PUBLIC_STRIPE_SECRET_KEY; // want "`NEXT_PUBLIC_STRIPE_SECRET_KEY` is built into the code"
export const again = process.env.NEXT_PUBLIC_STRIPE_SECRET_KEY;
export const db = import.meta.env.VITE_DB_PASSWORD; // want "`VITE_DB_PASSWORD` is built into the code"
export const role = process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY; // want "`NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY` is built"
export const key = process.env.REACT_APP_PRIVATE_KEY; // want "`REACT_APP_PRIVATE_KEY` is built"
export const anon = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY;
export const publishable = process.env.NEXT_PUBLIC_STRIPE_PUBLISHABLE_KEY;
export const server = process.env.STRIPE_SECRET_KEY;
export const vite = process.env.VITE_SECRET;
export const name = import.meta.env.VITE_SECRETARY_NAME;
"#,
    );
}

#[test]
fn redirect_to_page_url_value() {
    example(
        "redirect-to-page-url-value",
        r#"
export function afterLogin() {
  const params = new URLSearchParams(window.location.search);
  const next = params.get("next");
  if (next) {
    window.location.href = next; // want "an address taken from the page's URL"
  }
  location.assign(decodeURIComponent(params.get("to") || "/")); // want "an address taken from the page's URL"
  window.location = new URL(location.href).searchParams.get("r") ?? "/"; // want "an address taken from the page's URL"
  location.replace(location.hash.slice(1)); // want "an address taken from the page's URL"
}
export function checked() {
  const params = new URLSearchParams(location.search);
  const next = params.get("next") || "/";
  if (next.startsWith("/") && !next.startsWith("//")) {
    location.href = next;
  }
  const back = params.get("back");
  if (isSafe(back)) {
    location.href = back;
  }
  const other = params.get("other");
  location.href = "/app/" + other;
  location.href = `/app/${other}`;
  const fixed = "/home";
  location.href = fixed;
}
declare function isSafe(v: string | null): v is string;
"#,
    );
}

#[test]
fn redirect_to_page_url_value_in_components() {
    tsx_example(
        "redirect-to-page-url-value",
        r#"
import { useSearchParams } from "next/navigation";
import { useRouter } from "next/router";
export function Done() {
  const searchParams = useSearchParams();
  const router = useRouter();
  const go = () => {
    window.location.href = searchParams.get("callbackUrl") as string; // want "an address taken from the page's URL"
  };
  const back = () => {
    window.location.href = router.query.returnTo as string; // want "an address taken from the page's URL"
  };
  return <button onClick={go} onDoubleClick={back}>go</button>;
}
"#,
    );
}

#[test]
fn merge_without_prototype_guard() {
    example(
        "merge-without-prototype-guard",
        r#"
type Obj = Record<string, any>;
export function merge(target: Obj, source: Obj): Obj {
  for (const key in source) {
    if (typeof source[key] === "object" && source[key] !== null) {
      if (!target[key]) target[key] = {};
      merge(target[key], source[key]); // want "this merge copies every key into the target"
    } else {
      target[key] = source[key];
    }
  }
  return target;
}
export const deep = (a: Obj, b: Obj): Obj => {
  Object.keys(b).forEach((k) => {
    a[k] = isObject(b[k]) ? deep(a[k] ?? {}, b[k]) : b[k]; // want "this merge copies every key"
  });
  return a;
};
export function guarded(target: Obj, source: Obj): Obj {
  for (const [key, value] of Object.entries(source)) {
    if (key === "constructor" || key === "prototype") continue;
    target[key] = isObject(value) ? guarded(target[key] ?? {}, value) : value;
  }
  return target;
}
export function shallow(target: Obj, source: Obj): Obj {
  for (const key in source) {
    target[key] = source[key];
  }
  return target;
}
export function clone(value: Obj): Obj {
  const out: Obj = {};
  for (const key in value) {
    out[key] = isObject(value[key]) ? clone(value[key]) : value[key];
  }
  return out;
}
declare function isObject(v: unknown): v is Obj;
"#,
    );
}

#[test]
fn merge_without_prototype_guard_leaves_files_naming_proto_alone() {
    example(
        "merge-without-prototype-guard",
        r#"
const BLOCKED = new Set(["__proto__"]);
export function merge(target: any, source: any) {
  for (const key in source) {
    if (BLOCKED.has(key)) continue;
    target[key] = typeof source[key] === "object" ? merge(target[key] || {}, source[key]) : source[key];
  }
  return target;
}
"#,
    );
}

#[test]
fn merge_without_prototype_guard_leaves_rewrites_in_place_alone() {
    example(
        "merge-without-prototype-guard",
        r"
export function sanitize(schema: any): any {
  const copy = { ...schema };
  for (const key of Object.keys(copy.properties)) {
    copy.properties[key] = sanitize(copy.properties[key]);
  }
  return copy;
}
",
    );
}

#[test]
fn electron_unsafe_web_preferences() {
    example(
        "electron-unsafe-web-preferences",
        r#"
import { BrowserWindow } from "electron";
export const unsafe = new BrowserWindow({
  webPreferences: {
    nodeIntegration: true, // want "`nodeIntegration: true` gives the page's scripts Node"
    contextIsolation: false, // want "`contextIsolation: false` lets the page's scripts reach"
    webSecurity: false, // want "`webSecurity: false` turns off the same-origin policy"
  },
});
export const safe = new BrowserWindow({
  webPreferences: { nodeIntegration: false, contextIsolation: true, sandbox: true, preload: "p.js" },
});
export const other = { nodeIntegration: true };
"#,
    );
}

#[test]
fn cors_reflects_origin_with_credentials() {
    example(
        "cors-reflects-origin-with-credentials",
        r#"
import cors from "cors";
import express from "express";
const app = express();
app.use(cors({ origin: true, credentials: true })); // want "this `origin` accepts every site"
app.use(cors({ origin: (origin, cb) => cb(null, true), credentials: true })); // want "this `origin` accepts every site"
app.use(cors({ origin: true }));
app.use(cors({ origin: ["https://a.example"], credentials: true }));
app.use(cors({ origin: (o: string, cb: any) => cb(null, o === "https://a.example"), credentials: true }));
app.use((req: any, res: any, next: any) => {
  res.setHeader("Access-Control-Allow-Origin", req.headers.origin); // want "the request's own origin is allowed back"
  res.setHeader("Access-Control-Allow-Credentials", "true");
  next();
});
const allowed = ["https://a.example"];
app.use((req: any, res: any, next: any) => {
  if (allowed.includes(req.headers.origin)) {
    res.setHeader("Access-Control-Allow-Origin", req.headers.origin);
    res.setHeader("Access-Control-Allow-Credentials", "true");
  }
  next();
});
app.use((req: any, res: any, next: any) => {
  res.header("Access-Control-Allow-Origin", req.get("origin"));
  next();
});
"#,
    );
}

#[test]
fn weak_password_hash_cost() {
    example(
        "weak-password-hash-cost",
        r#"
import bcrypt from "bcryptjs";
import { pbkdf2Sync } from "node:crypto";
const ROUNDS = 6;
export async function store(password: string, salt: Buffer) {
  const a = await bcrypt.hash(password, 4); // want "4 rounds make this password hash cheap to guess"
  const b = bcrypt.genSaltSync(ROUNDS); // want "6 rounds make this password hash"
  const c = pbkdf2Sync(password, salt, 1000, 32, "sha256"); // want "1000 iterations make this password hash"
  const d = await bcrypt.hash(password, 12);
  const e = pbkdf2Sync(password, salt, 600000, 32, "sha256");
  const f = await bcrypt.hash(password, await bcrypt.genSalt());
  return [a, b, c, d, e, f];
}
export function other(hash: (a: string, b: number) => string) {
  return hash("x", 1);
}
"#,
    );
}

#[test]
fn regexp_from_request() {
    example(
        "regexp-from-request",
        r#"
export function search(req: any, items: string[]) {
  const pattern = new RegExp(req.query.search, "i"); // want "this pattern comes from the request"
  const { q } = req.query;
  const again = RegExp(q); // want "this pattern comes from the request"
  const safe = new RegExp(escapeRegExp(req.query.search));
  const fixed = new RegExp("^[a-z]+$");
  return items.filter((i) => pattern.test(i) || again.test(i) || safe.test(i) || fixed.test(i));
}
declare function escapeRegExp(s: string): string;
"#,
    );
}

#[test]
fn password_in_token_payload() {
    example(
        "password-in-token-payload",
        r#"
import jwt from "jsonwebtoken";
export function issue(user: { id: string; email: string; password: string }, key: string) {
  const password = user.password;
  const a = jwt.sign({ id: user.id, password: user.password }, key); // want "this password is exposed"
  const b = jwt.sign({ sub: user.id, password }, key); // want "this password is exposed"
  const c = jwt.sign({ sub: user.id, email: user.email }, key, { expiresIn: "1h" });
  return [a, b, c];
}
"#,
    );
}

#[test]
fn stack_trace_in_response() {
    example(
        "stack-trace-in-response",
        r#"
import express from "express";
const app = express();
app.get("/", async (req: any, res: any) => {
  try {
    await work();
  } catch (err: any) {
    res.status(500).json({ error: err.message, stack: err.stack }); // want "this stack trace goes to the client"
  }
});
app.use((err: any, req: any, res: any, next: any) => {
  res.status(500).send(err.stack); // want "this stack trace goes to the client"
});
app.use((err: any, req: any, res: any, next: any) => {
  console.error(err.stack);
  res.status(500).json({ error: "internal error", stack: process.env.NODE_ENV === "development" ? err.stack : undefined });
  if (app.get("env") === "development") {
    res.send(err.stack);
  }
});
declare function work(): Promise<void>;
"#,
    );
}

#[test]
fn mass_assignment_from_request_body() {
    example(
        "mass-assignment-from-request-body",
        r#"
import mongoose from "mongoose";
const User = mongoose.model("User", new mongoose.Schema({ name: String, role: String }));
export async function handlers(req: any, prisma: any) {
  const a = await User.create(req.body); // want "the whole request body goes into the record"
  const b = await User.findByIdAndUpdate(req.params.id, { ...req.body }); // want "the whole request body"
  const c = new User(req.body); // want "the whole request body"
  const d = await prisma.user.update({ where: { id: 1 }, data: req.body }); // want "the whole request body"
  const { name } = req.body;
  const e = await User.create({ name });
  const f = await User.findByIdAndUpdate(req.params.id, { name: req.body.name });
  const g = await User.find(req.body.filter);
  return [a, b, c, d, e, f, g];
}
"#,
    );
}

#[test]
fn electron_unsafe_web_preferences_needs_electron() {
    example(
        "electron-unsafe-web-preferences",
        r"
export const options = { webPreferences: { nodeIntegration: true } };
",
    );
}

#[test]
fn next_image_any_host() {
    common::example_at(
        "next-image-any-host",
        "next.config.ts",
        r#"
const config = {
  images: {
    remotePatterns: [
      { protocol: "https", hostname: "**" }, // want "this pattern lets the image optimizer fetch from any host"
      { protocol: "https", hostname: "cdn.example.com" },
      { protocol: "https", hostname: "**.example.com" },
      { protocol: "https", pathname: "/img/**" }, // want "fetch from any host"
    ],
  },
};
export default config;
"#,
    );
}

#[test]
fn next_image_any_host_only_in_next_config() {
    common::example_at(
        "next-image-any-host",
        "src/config.ts",
        r#"
export const config = { images: { remotePatterns: [{ hostname: "**" }] } };
"#,
    );
}

#[test]
fn next_image_svg_without_csp() {
    common::example_at(
        "next-image-svg-without-csp",
        "next.config.mjs",
        r#"
export const a = { images: { dangerouslyAllowSVG: true } }; // want "SVG files are served from the site's origin"
export const b = { images: { dangerouslyAllowSVG: true, contentSecurityPolicy: "default-src 'self'; script-src 'none'; sandbox;" } };
export const c = { images: { dangerouslyAllowSVG: false } };
"#,
    );
}
