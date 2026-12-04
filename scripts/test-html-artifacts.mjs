// Checks the exact Rust-generated wrapper in Chromium. Generate fixtures:
// PITWALL_HTML_REVIEW_ROOT=/tmp/html-review cargo test -p pitwall-app emit_browser_fixture -- --ignored
// Then start an isolated headless Chrome with a debugging port and run:
// node scripts/test-html-artifacts.mjs /tmp/html-review 9346
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { open } from "../website/scripts/cdp.mjs";

const [root, port = "9346"] = process.argv.slice(2);
assert(root, "pass the Rust fixture directory");
const results = [];
for (const scripts of [false, true]) {
  const p = await open(Number(port), { W: 900, H: 600, DPR: 1, theme: "dark" });
  try {
    let child;
    p.listeners.push(m => {
      if (m.method === "Target.attachedToTarget" && m.params.targetInfo.type === "iframe") child = m.params.sessionId;
    });
    await p.s("Target.setAutoAttach", { autoAttach: true, flatten: true, waitForDebuggerOnStart: false });
    await p.s("Page.navigate", { url: readFileSync(`${root}/scripts-${scripts}.url`, "utf8") });
    for (let i = 0; i < 50 && !child; i++) await p.sleep(20);
    assert(child, "the isolated artifact iframe loads");
    const evaluate = async expression => {
      const r = await p.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }, child);
      assert(!r.exceptionDetails, JSON.stringify(r.exceptionDetails));
      return r.result.value;
    };
    // Wait for the child's parser, without relying on wall-clock delays.
    for (let i = 0; i < 50 && !(await evaluate("!!document.getElementById('counter')")); i++) await p.sleep(20);
    assert.equal(await evaluate("!!window.ran"), scripts, "scripts follow the user's switch");
    assert.equal(await evaluate("document.getElementById('counter').textContent"), "Count: 0");
    await evaluate("document.getElementById('counter').click()");
    assert.equal(await evaluate("document.getElementById('counter').textContent"), scripts ? "Count: 1" : "Count: 0");
    const isolation = await evaluate(`(async () => {
      const blocked = fn => { try { fn(); return false; } catch { return true; } };
      return {
        parent: blocked(() => parent.document.body),
        cookies: blocked(() => document.cookie),
        storage: blocked(() => localStorage.setItem('escape', 'yes')),
        network: await fetch('http://127.0.0.1:5376/must-not-fetch').then(() => false, () => true),
        popups: window.open('about:blank') === null,
        topNavigation: blocked(() => { top.location.href = 'https://example.com/escape'; }),
        imageBlocked: document.querySelector('img').naturalWidth === 0,
        noHostBridge: typeof window.__TAURI__ === 'undefined'
      };
    })()`);
    for (const [name, passed] of Object.entries(isolation)) assert.equal(passed, true, name);
    await p.shot(`${root}/scripts-${scripts}.png`);
    results.push({ scripts, interactive: scripts, isolation });
  } finally { await p.close(); }
}
writeFileSync(`${root}/browser-verification.json`, JSON.stringify(results, null, 2) + "\n");
console.log("HTML rendering, script controls and eight isolation checks passed in both modes.");
