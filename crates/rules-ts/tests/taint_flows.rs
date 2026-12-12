mod common;

use common::project_example;

#[test]
fn sql_query_from_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "routes/users.js",
                r#"
const express = require("express");
const db = require("../db");
const { findUser } = require("../db");

const router = express.Router();

router.get("/users", (req, res) => {
  const { name } = req.query;
  db.pool.query(`SELECT * FROM users WHERE name = '${name}'`); // want "input reaches the text of an SQL query through `db.pool.query`"
  db.pool.query("SELECT * FROM users WHERE name = ?", [name]);
  // The options of an ORM's query, an object or a list, are not the text of a query.
  const orm = connect();
  orm.query({ where: req.query });
  orm.query({ name: req.query.name, limit: 10 });
  orm.query([req.query.name]);
  const page = parseInt(req.query.page, 10);
  db.pool.query("SELECT * FROM users LIMIT 20 OFFSET " + page);
  db.findPage(page);
  findUser(name).then((rows) => res.json(rows)); // want "input reaches the text of an SQL query through `query`"
});

module.exports = router;
"#,
            ),
            (
                "db.js",
                r#"
const mysql = require("mysql");

const pool = mysql.createPool({});

function where(name) {
  return "name = '" + name + "'";
}

function findUser(name) {
  return pool.query("SELECT * FROM users WHERE " + where(name));
}

function findPage(page) {
  return pool.query("SELECT * FROM users LIMIT 20 OFFSET " + page);
}

module.exports = { pool, findUser, findPage };
"#,
            ),
        ],
    );
}

#[test]
fn request_value_in_command() {
    project_example(
        "request-value-in-command",
        &[(
            "src/server.ts",
            r#"
import { exec, execFile } from "child_process";
import express, { Request, Response } from "express";

const app = express();

app.post("/ping", (req: Request, res: Response) => {
  const host = req.body.host;
  exec("ping -c 1 " + host, (err, out) => { // want "input reaches a command through `child_process.exec`"
    res.send(String(out).length);
  });
  execFile("ping", ["-c", "1", host]);
  const other = req.body.other;
  const allowed = ["localhost", "example.org"];
  if (allowed.includes(other)) {
    exec("ping -c 1 " + other);
  }
});

export async function handle(request: Request, response: Response) {
  const tool = request.params.tool;
  exec(tool); // want "input reaches a command through `child_process.exec`"
  response.end();
}
"#,
        )],
    );
}

#[test]
fn request_path_in_file_access() {
    project_example(
        "request-path-in-file-access",
        &[(
            "app.js",
            r#"
const fs = require("fs");
const path = require("path");

exports.download = function (req, res) {
  const file = path.join(__dirname, "files", req.query.name);
  fs.readFile(file, (err, data) => res.end(data)); // want "input reaches a file path through `fs.readFile`"
  res.sendFile(path.join(__dirname, "files", path.basename(req.query.name)));
  res.download(req.params.file); // want "input reaches a file path through `express.Response.download`"
};

const root = path.join(__dirname, "public");
exports.serve = function (req, res) {
  // A path checked to stay inside the directory.
  const file = path.resolve(root, req.query.name);
  if (!file.startsWith(root + path.sep)) {
    return res.status(403).end();
  }
  fs.readFile(file, (err, data) => res.end(data));
};
"#,
        )],
    );
}

#[test]
fn request_url_fetched() {
    project_example(
        "request-url-fetched",
        &[(
            "src/app/api/proxy/route.ts",
            r#"
import { NextRequest, NextResponse } from "next/server";
import axios from "axios";

export async function GET(request: NextRequest) {
  const target = request.nextUrl.searchParams.get("url");
  const page = await fetch(target); // want "input reaches the address of an outgoing connection through `fetch`"
  const user = request.nextUrl.searchParams.get("user");
  await axios.get("https://api.example.org/users/" + user);
  return NextResponse.json({ status: page.status });
}
"#,
        )],
    );
}

#[test]
fn open_redirect() {
    project_example(
        "open-redirect",
        &[(
            "server.js",
            r#"
const express = require("express");
const app = express();

function isSafeTarget(url) {
  return url.startsWith("/") && !url.startsWith("//");
}

app.get("/login", (req, res) => {
  const next = req.query.next;
  if (isSafeTarget(next)) {
    return res.redirect(next);
  }
  res.redirect(req.query.back); // want "input reaches a redirect target through `express.Response.redirect`"
});

app.get("/out", (req, res) => {
  res.status(302).redirect(req.query.to); // want "input reaches a redirect target through `express.Response.redirect`"
});
"#,
        )],
    );
}

/// A target read from an object the module holds, and a fixed path on the host of the
/// request, stay on the site; a key of a map built from the request does not.
#[test]
fn redirects_to_what_the_module_holds() {
    project_example(
        "open-redirect",
        &[(
            "server.js",
            r#"
const express = require("express");
const app = express();
const TARGETS = { billing: "/billing", profile: "/account/profile" };

app.get("/go", (req, res) => {
  res.redirect(TARGETS[String(req.query.to)] ?? "/");
});

app.get("/home", (req, res) => {
  res.redirect(new URL("/", req.query.base).toString());
});

// A path of this host on the base, as the signin page with the address to go back to.
app.get("/signin", (req, res) => {
  const url = new URL(req.url, "http://localhost");
  const back = encodeURIComponent(String(req.query.back));
  res.redirect(new URL(`/signin?callbackUrl=${back}`, url.origin).toString());
  res.redirect(new URL("/unsubscribe/" + req.query.token, req.url).toString());
});

// The scheme and host the request came with are this site.
app.get("/https", (req, res) => {
  res.redirect(`https://${req.get("host")}${req.url}`); // want "input reaches a redirect target through `express.Response.redirect`"
  res.redirect(`https://${req.get("host")}/home`);
  res.redirect(`${req.protocol}://${req.hostname}/home`);
  const own = new URL(req.url, "http://localhost");
  res.redirect(own.origin + "/home");
  res.redirect(new URL(String(req.query.next)).origin + "/home"); // want "input reaches a redirect target through `express.Response.redirect`"
});

app.get("/away", (req, res) => {
  res.redirect(new URL(`${req.query.path}/x`, req.url).toString()); // want "input reaches a redirect target through `express.Response.redirect`"
  res.redirect(new URL(`//${req.query.host}/x`, req.url).toString()); // want "input reaches a redirect target through `express.Response.redirect`"
});

app.get("/other", (req, res) => {
  const mine = { a: req.query.a };
  res.redirect(mine[req.query.k]); // want "input reaches a redirect target through `express.Response.redirect`"
});
"#,
        )],
    );
}

#[test]
fn open_redirect_after_a_check_named_for_it() {
    project_example(
        "open-redirect",
        &[(
            "server.js",
            r#"
const express = require("express");
const app = express();

app.get("/m", (req, res) => {
  const referrer = req.query.r;
  if (!isSiteUrl(referrer)) {
    return res.redirect("/");
  }
  return res.redirect(referrer);
});

app.get("/n", (req, res) => {
  const target = req.query.next;
  if (!_allow_redirect(target)) {
    return res.redirect("/");
  }
  res.redirect(target);
});

app.get("/p", (req, res) => {
  const next = String(req.query.next ?? "/");
  const safe = next.startsWith("/") && !next.startsWith("//") ? next : "/";
  res.redirect(safe);
});

const TARGETS = new Set(["/billing", "/profile"]);

app.get("/q", (req, res) => {
  const to = String(req.query.to);
  if (!TARGETS.has(to)) {
    return res.redirect("/");
  }
  res.redirect(to);
});

const HOSTS = new Set(["app.example.com"]);

app.get("/r", (req, res) => {
  const target = String(req.query.next);
  if (!HOSTS.has(new URL(target).hostname)) {
    return res.redirect("/");
  }
  res.redirect(target);
});

app.get("/o", (req, res) => {
  res.redirect(`${req.query.base}/done`); // want "input reaches a redirect target through `express.Response.redirect`"
});
"#,
        )],
    );
}

#[test]
fn request_value_in_page() {
    project_example(
        "request-value-in-page",
        &[(
            "server.js",
            r#"
const express = require("express");
const escapeHtml = require("escape-html");
const users = require("./users");
const app = express();

app.get("/hello", (req, res) => {
  res.send("<h1>Hello " + req.query.name + "</h1>"); // want "input reaches an HTML response through `express.Response.send`"
  res.send("<h1>Hello " + escapeHtml(req.query.name) + "</h1>");
  res.json({ name: req.query.name });
});

app.get("/text", (req, res) => {
  res.type("text/plain").send(req.query.name);
});

// Objects, arrays and values awaited from a call are sent as JSON.
app.get("/users/:id", async (req, res) => {
  const user = await users.findById(req.params.id);
  res.send(user);
  res.send({ id: req.params.id, found: true });
  res.send([req.params.id]);
  res.send(`<p>${req.params.id}</p>`); // want "input reaches an HTML response through `express.Response.send`"
  res.send(req.params.id); // want "input reaches an HTML response through `express.Response.send`"
});
"#,
        )],
    );
}

#[test]
fn xpath_from_request() {
    project_example(
        "xpath-from-request",
        &[(
            "search.js",
            r#"
const xpath = require("xpath");

module.exports = (doc) => (req, res) => {
  const nodes = xpath.select("//user[name='" + req.query.name + "']", doc); // want "input reaches an XPath expression through `xpath.select`"
  res.json(nodes.length);
};
"#,
        )],
    );
}

#[test]
fn request_value_deserialized() {
    project_example(
        "request-value-deserialized",
        &[(
            "profile.js",
            r#"
const serialize = require("node-serialize");

exports.load = (req, res) => {
  const profile = serialize.unserialize(Buffer.from(req.cookies.profile, "base64").toString()); // want "input reaches a deserializer through `node-serialize.unserialize`"
  res.json(profile.id);
};
"#,
        )],
    );
}

#[test]
fn request_value_evaluated() {
    project_example(
        "request-value-evaluated",
        &[(
            "calc.ts",
            r#"
import Koa from "koa";

const app = new Koa();

app.use(async (ctx) => {
  const expression = ctx.request.body.expression;
  ctx.body = eval(expression); // want "input reaches code that is run through `eval`"
  const n = Number(ctx.query.n);
  ctx.body = eval("1 + " + n);
});
"#,
        )],
    );
}

#[test]
fn request_value_logged() {
    project_example(
        "request-value-logged",
        &[(
            "src/users.controller.ts",
            r#"
import { Body, Controller, Post } from "@nestjs/common";

@Controller("users")
export class UsersController {
  @Post()
  create(@Body() body: { name: string }) {
    console.log("creating user " + body.name); // want "input reaches a log line through `console.log`"
    console.log("creating user " + encodeURIComponent(body.name));
    return body.name.length;
  }
}
"#,
        )],
    );
}

#[test]
fn whole_request_passed_to_helper_is_not_input() {
    project_example(
        "sql-query-from-request",
        &[(
            "handlers.js",
            r#"
const db = require("./db");
const auth = require("auth-lib");

exports.list = async (req, res) => {
  const user = auth.currentUser(req);
  await db.pool.query("SELECT * FROM items WHERE owner = '" + user.id + "'");
  const term = auth.normalize(req.query.term);
  await db.pool.query("SELECT * FROM items WHERE name = '" + term + "'"); // want "input reaches the text of an SQL query through `db.pool.query`"
  res.end();
};
"#,
        )],
    );
}

/// A function of the project that answers a check of its argument is a check where its
/// answer is tested, also negated. The values of one request share its origin, so the
/// check holds for a value a function gets as a parameter, not for one read from `req`.
#[test]
fn checks_in_functions_of_the_project() {
    project_example(
        "open-redirect",
        &[
            (
                "server.ts",
                r#"
import express, { Response } from "express";
import { isRelative } from "./links";

const app = express();

function back(res: Response, next: string) {
  if (!isRelative(next)) {
    return res.redirect("/");
  }
  res.redirect(next);
}

function away(res: Response, next: string) {
  isRelative(next);
  res.redirect(next); // want "input reaches a redirect target through `express.Response.redirect`"
}

app.get("/done", (req, res) => {
  back(res, String(req.query.next));
});

app.get("/away", (req, res) => {
  away(res, String(req.query.next));
});
"#,
            ),
            (
                "links.ts",
                r#"
export function isRelative(u: string): boolean {
  return u.startsWith("/") && !u.startsWith("//");
}
"#,
            ),
        ],
    );
}

/// Input only in the query string of an address that starts with a value that carries
/// none, such as a settings path a class holds, chooses neither the host nor the page.
#[test]
fn input_only_in_the_query_of_a_fixed_address() {
    project_example(
        "open-redirect",
        &[
            (
                "shared/FigmaUtils.ts",
                r#"
export class FigmaUtils {
  private static settingsUrl = settingsPath("figma");

  static errorUrl(error: string) {
    return `${this.settingsUrl}?error=${error}`;
  }

  static plain(error: string) {
    return "/settings/integrations?error=" + error;
  }

  static anywhere(path: string) {
    return `${path}?error=1`;
  }
}

function settingsPath(name: string) {
  return "/settings/integrations/" + name;
}
"#,
            ),
            (
                "server.ts",
                r#"
import express from "express";
import { FigmaUtils } from "./shared/FigmaUtils";
const app = express();

app.get("/figma.callback", (req, res) => {
  res.redirect(FigmaUtils.errorUrl(String(req.query.error)));
  res.redirect(FigmaUtils.plain(String(req.query.error)));
  res.redirect(FigmaUtils.anywhere(String(req.query.to))); // want "input reaches a redirect target through `express.Response.redirect`"
});
"#,
            ),
        ],
    );
}
