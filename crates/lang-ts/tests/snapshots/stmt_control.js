if (a) b(); else if (c) { d(); } else e();
for (let i = 0, n = xs.length; i < n; i++) continue;
for (;;) break;
for (const key in object) {}
for (const [k, v] of map.entries()) {}
for await (const chunk of stream) {}
for (x of xs);
while (running) step();
do { tick(); } while (busy)
outer: for (const row of rows) {
  inner: for (const cell of row) {
    if (cell) continue outer;
    break inner;
  }
}
switch (kind) {
  case 1:
  case 2: handle(); break;
  default:
    fallback();
}
try { risky(); } catch (error) { log(error); } finally { done(); }
try { risky(); } catch { }
throw new Error("failed");
debugger;
with (scope) { use(); }
;
label: function f() {}
