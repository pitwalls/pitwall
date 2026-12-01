// Real-browser navigation regressions against built static pages. No app server,
// framework or browser package is needed: set CHROME_BIN if Chrome is not in a
// usual location. Run `pnpm build --skip-demo --base /pitwall/` first.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, resolve, relative } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { open } from "./cdp.mjs";
import { verifyExtensions } from "./browser-extensions.mjs";
import { verifyDocsTables } from "./browser-docs-tables.mjs";

const site = resolve(import.meta.dirname, "..");
const dist = process.env.DOCS_DIST ? resolve(process.env.DOCS_DIST) : join(site, "dist");
const home = readFileSync(join(dist, "docs/index.html"), "utf8");
assert.equal(typeof WebSocket, "function", "Browser checks require Node's global WebSocket; use the Node version from CI");
const base = home.match(/src="([^"<>]*?)assets\/[^"<>]+\.js"/)?.[1];
assert.ok(base?.startsWith("/"), "build the website before running browser tests");
const chromeBin = process.env.CHROME_BIN ?? [
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser", "/opt/google/chrome/chrome",
].find(existsSync);
assert.ok(chromeBin, "Set CHROME_BIN to a Chrome/Chromium executable");
const requests = [];
let failOnce;
let slow;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  const dest = req.headers["sec-fetch-dest"];
  requests.push({ path, dest });
  if (path === slow && dest === "empty") await sleep(300);
  if (path === failOnce && dest === "empty") {
    failOnce = null;
    res.writeHead(503).end("temporarily unavailable");
    return;
  }
  try {
    if (!path.startsWith(base)) throw new Error("outside base");
    let file = resolve(dist, decodeURIComponent(path.slice(base.length)));
    if (relative(dist, file).startsWith("..")) throw new Error("outside dist");
    if (path.endsWith("/")) file = join(file, "index.html");
    const data = readFileSync(file);
    res.setHeader("Content-Type", `${types[extname(file)] ?? "application/octet-stream"}; charset=utf-8`);
    res.end(data);
  } catch {
    res.writeHead(404, { "Content-Type": "text/html" }).end("Not found");
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const origin = `http://127.0.0.1:${server.address().port}`;
const url = (path = "") => `${origin}${base}docs/${path}`;
const profile = mkdtempSync(join(tmpdir(), "pitwall-docs-browser-"));
const chrome = spawn(chromeBin, ["--headless=new", "--disable-gpu", "--no-sandbox", "--no-first-run", "--no-default-browser-check", "--remote-debugging-port=0", `--user-data-dir=${profile}`], { stdio: "ignore" });
let browser;
const screenshots = process.env.DOCS_SCREENSHOTS;
if (screenshots) mkdirSync(screenshots, { recursive: true });
let checks = 0;
const passed = (name) => { checks++; console.log(`✓ ${name}`); };
try {
  const portFile = join(profile, "DevToolsActivePort");
  const deadline = Date.now() + 10000;
  while (!existsSync(portFile)) {
    if (Date.now() > deadline || chrome.exitCode !== null) throw new Error("Chrome did not start");
    await sleep(50);
  }
  const port = Number(readFileSync(portFile, "utf8").split("\n")[0]);
  browser = await open(port, { W: 1440, H: 1000, DPR: 1, theme: "dark" });
  const b = browser;
  const until = async (expression, label = expression) => {
    const end = Date.now() + 10000;
    while (Date.now() < end) {
      try { if (await b.ev(expression)) return; } catch { /* a native page navigation can replace the context */ }
      await sleep(25);
    }
    throw new Error(`Timed out: ${label}`);
  };
  const at = async (path) => {
    await until(`location.href === ${JSON.stringify(url(path))} && document.querySelector(".docs-outline") && !document.querySelector("main[aria-busy]")`, path);
    await b.ev("new Promise(requestAnimationFrame)");
  };
  const clickLink = async (path) => {
    await b.ev(`Array.from(document.querySelectorAll(".docs-nav a")).find(a=>a.href===${JSON.stringify(url(path))}).click()`);
    await at(path);
    await b.ev("new Promise(requestAnimationFrame)");
  };
  await b.s("Page.navigate", { url: url("extensions/settings/") });
  await at("extensions/settings/");
  await b.ev('window.docsSentinel="persistent"; window.docsNavNode=document.querySelector(".docs-sidebar"); document.querySelector(".docs-nav").scrollTop=120');
  const sidebarBefore = await b.ev('document.querySelector(".docs-nav").scrollTop');
  await clickLink("extensions/publishing/");
  assert.equal(await b.ev("window.docsSentinel"), "persistent");
  assert.equal(await b.ev('window.docsNavNode===document.querySelector(".docs-sidebar")'), true);
  assert.equal(await b.ev('document.querySelector(".docs-nav").scrollTop'), sidebarBefore);
  assert.equal(await b.ev("scrollY"), 0);
  assert.equal(await b.ev("document.activeElement.tagName"), "H1");
  assert.ok((await b.ev("document.title")).includes("Publishing"));
  assert.ok((await b.ev('document.querySelector("link[rel=canonical]").href')).endsWith("/docs/extensions/publishing/"));
  assert.equal(requests.filter((r) => r.dest === "document").length, 1);
  passed("docs links retain the document, sidebar node/scroll, theme controls and metadata");

  await b.key("/");
  await until('document.activeElement.id==="docs-filter"');
  await b.s("Input.insertText", { text: "Quick start" });
  await b.ev('Array.from(document.querySelectorAll(".docs-nav a")).find(a=>a.pathname.endsWith("/docs/quick-start/")).focus()');
  await b.key("Enter", { code: "Enter", vk: 13 });
  await at("quick-start/");
  assert.equal(await b.ev("document.activeElement.tagName"), "H1");
  await b.ev('document.querySelector("#docs-filter").value="";document.querySelector("#docs-filter").dispatchEvent(new Event("input"))');
  await b.click('document.querySelector("[data-theme-toggle]")');
  assert.equal(await b.ev("document.documentElement.dataset.theme"), "light");
  await b.click('document.querySelector("[data-theme-toggle]")');
  assert.equal(await b.ev("document.documentElement.dataset.theme"), "dark");
  await b.ev('document.documentElement.removeAttribute("data-theme");localStorage.removeItem("pitwall-theme")');
  passed("page finder keyboard shortcut, Enter navigation and persistent theme controls work");

  await clickLink("settings/");
  await b.ev('scrollTo(0,920); document.querySelector(".docs-nav").scrollTop=80');
  await b.ev("new Promise(requestAnimationFrame)");
  const old = await b.ev('({y:scrollY,nav:document.querySelector(".docs-nav").scrollTop})');
  await clickLink("quick-start/");
  await b.ev("scrollTo(0,1230)");
  await b.ev("new Promise(requestAnimationFrame)");
  await b.ev("history.back()");
  await at("settings/");
  await b.ev("new Promise(requestAnimationFrame)");
  assert.equal(await b.ev("scrollY"), old.y);
  assert.equal(await b.ev('document.querySelector(".docs-nav").scrollTop'), old.nav);
  await b.ev("history.forward()");
  await at("quick-start/");
  await b.ev("new Promise(requestAnimationFrame)");
  assert.equal(await b.ev("scrollY"), 1230);
  passed("Back and Forward restore article and sidebar scroll positions");

  const hash = await b.ev('document.querySelector("article h2[id]").id');
  await b.ev(`document.querySelector(".docs-outline a").click()`);
  await at(`quick-start/#${hash}`);
  const target = await b.ev(`document.getElementById(${JSON.stringify(hash)}).getBoundingClientRect().top`);
  assert.ok(target >= 65 && target <= 165, `anchor under header: ${target}`);
  assert.equal(await b.ev("document.activeElement.id"), hash);
  const length = await b.ev("history.length");
  await b.ev("scrollTo(0,1500);document.querySelector('.docs-outline a').click()");
  assert.equal(await b.ev("history.length"), length);
  assert.ok((await b.ev(`document.getElementById(${JSON.stringify(hash)}).getBoundingClientRect().top`)) < 165);
  await clickLink("extensions/platform-services/");
  const deepHash = await b.ev('document.querySelector("article h4[id]").id');
  await b.ev(`location.hash=${JSON.stringify(deepHash)}`);
  await at(`extensions/platform-services/#${deepHash}`);
  const deepTop = await b.ev(`document.getElementById(${JSON.stringify(deepHash)}).getBoundingClientRect().top`);
  assert.ok(deepTop >= 65 && deepTop <= 165, `deep anchor remains visible below header: ${deepTop}`);
  passed("same-page, repeated and deep anchors align below the header and preserve focus/history");

  // Exercise native fragment changes separately from intercepted link clicks.
  // Their popstate/hashchange sequence must keep distinct history entries and
  // preserve the position left before the browser jumps to the heading.
  for (const mode of ["location.hash", "address bar"]) {
    await clickLink("settings/");
    await b.ev('scrollTo(0,620);document.querySelector(".docs-nav").scrollTop=55');
    await b.ev("new Promise(requestAnimationFrame)");
    const nativeBefore = await b.ev('({id:history.state.pitwallDocs.id,y:scrollY,nav:document.querySelector(".docs-nav").scrollTop})');
    const nativeHash = await b.ev('document.querySelectorAll("article h2[id]")[2].id');
    if (mode === "location.hash") await b.ev(`location.hash=${JSON.stringify(nativeHash)}`);
    else await b.s("Page.navigate", { url: url(`settings/#${nativeHash}`) });
    await at(`settings/#${nativeHash}`);
    const nativeId = await b.ev('history.state.pitwallDocs.id');
    assert.notEqual(nativeId, nativeBefore.id, "native hash entry gets an independent history identity");
    await b.ev('scrollTo(0,1350);document.querySelector(".docs-nav").scrollTop=95');
    await b.ev("new Promise(requestAnimationFrame)");
    const nativeAfter = await b.ev('({y:scrollY,nav:document.querySelector(".docs-nav").scrollTop})');
    await clickLink("quick-start/");
    await b.ev("history.back()");
    await at(`settings/#${nativeHash}`);
    assert.deepEqual(await b.ev('({y:scrollY,nav:document.querySelector(".docs-nav").scrollTop})'), nativeAfter);
    await b.ev("history.back()");
    await at("settings/");
    assert.deepEqual(await b.ev('({y:scrollY,nav:document.querySelector(".docs-nav").scrollTop})'), { y: nativeBefore.y, nav: nativeBefore.nav });
    await b.ev("history.forward()");
    await at(`settings/#${nativeHash}`);
    assert.equal(await b.ev('history.state.pitwallDocs.id'), nativeId);
    assert.deepEqual(await b.ev('({y:scrollY,nav:document.querySelector(".docs-nav").scrollTop})'), nativeAfter);
    // A link to the unfragmented page must navigate to its top, not be mistaken
    // for a repeated URL because the navigator retained its pre-hash URL.
    await clickLink("settings/");
    assert.equal(await b.ev("scrollY"), 0);
    assert.equal(await b.ev("window.docsSentinel"), "persistent", mode);
  }
  passed("native and address-bar hash entries keep independent identities, scroll positions and current URLs");

  // A bookmark that predates the CLI page split must reach its new child without a reload.
  await b.ev(`{ const a=document.createElement("a"); a.href=${JSON.stringify(url("cli/#agent-new"))};document.querySelector("article").append(a);a.click(); }`);
  await at("cli/agent/#agent-new");
  assert.equal(await b.ev("window.docsSentinel"), "persistent");
  assert.equal(await b.ev("document.activeElement.id"), "agent-new");
  passed("legacy CLI anchors resolve after an enhanced navigation");

  // Ensure lazy screenshots reserve layout even before their bytes are decoded.
  await clickLink("extensions/settings/");
  await b.ev("scrollTo(0,3000)");
  await sleep(100);
  const imageY = await b.ev("scrollY");
  await clickLink("quick-start/");
  await b.ev("history.back()");
  await at("extensions/settings/");
  await sleep(150);
  assert.equal(await b.ev("scrollY"), imageY);
  assert.equal(await b.ev('Array.from(document.querySelectorAll("article img.shot")).every(i=>i.hasAttribute("width")&&i.hasAttribute("height"))'), true);
  passed("history restores image-heavy pages without lazy-image layout jumps");

  slow = `${base}docs/agents/`;
  await b.ev('Array.from(document.querySelectorAll(".docs-nav a")).find(a=>a.pathname.endsWith("/docs/agents/")).click()');
  await clickLink("detection/");
  await sleep(400);
  assert.equal(await b.ev("location.href"), url("detection/"));
  assert.equal(await b.ev("window.docsSentinel"), "persistent");
  slow = null;
  passed("a slow stale request cannot replace the last selected page");

  // Observe cancellation before suppressing browser defaults inside this test.
  for (const kind of ["control", "meta", "shift", "middle", "external", "blank", "download"]) {
    const prevented = await b.ev(`(() => {
      const a=document.createElement("a");a.href=${JSON.stringify(url("quick-start/"))};
      const kind=${JSON.stringify(kind)};
      if(kind==="external")a.href="https://example.invalid/docs/";
      if(kind==="blank")a.target="_blank";
      if(kind==="download")a.download="page.html";
      document.body.append(a);let prevented;
      document.addEventListener("click",e=>{prevented=e.defaultPrevented;e.preventDefault()},{once:true});
      a.dispatchEvent(new MouseEvent("click",{bubbles:true,cancelable:true,button:kind==="middle"?1:0,ctrlKey:kind==="control",metaKey:kind==="meta",shiftKey:kind==="shift"}));a.remove();return prevented;
    })()`);
    assert.equal(prevented, false, kind);
  }
  passed("modified, middle, external, new-tab and download links keep native browser behavior");

  await b.ev('document.querySelector("#docs-filter").value="Publishing";document.querySelector("#docs-filter").dispatchEvent(new Event("input"))');
  assert.equal(await b.ev('Array.from(document.querySelectorAll(".docs-nav li")).filter(li=>!li.hidden&&!li.closest("[hidden]")).length'), 1);
  await b.ev('document.querySelector("#docs-filter").value="no-such-page";document.querySelector("#docs-filter").dispatchEvent(new Event("input"))');
  assert.equal(await b.ev('document.querySelector(".docs-no-results").hidden'), false);
  await b.ev('document.querySelector("#docs-filter").value="";document.querySelector("#docs-filter").dispatchEvent(new Event("input"))');
  await clickLink("");
  assert.equal(await b.ev('document.querySelector(".docs-nav details[data-nav-family]").open'), true, "expanded families survive article changes");
  await b.ev('document.querySelectorAll(".docs-nav details").forEach(d=>d.open=false);document.querySelector(".docs-nav").scrollTop=0');
  await b.ev("document.fonts.ready");
  if (screenshots) await b.shot(join(screenshots, "docs-desktop-dark.png"));
  if (screenshots) {
    await clickLink("extensions/settings/");
    await b.shot(join(screenshots, "docs-article-desktop-dark.png"));
    await clickLink("");
    await b.ev('document.querySelector(".docs-nav").scrollTop=0');
  }
  await b.s("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "light" }] });
  if (screenshots) await b.shot(join(screenshots, "docs-desktop-light.png"));
  passed("page finder filters groups and exposes an accessible empty result");

  await b.s("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: false });
  await sleep(50);
  assert.equal(await b.ev('document.querySelector(".docs-menu").open'), false);
  assert.equal(await b.ev("document.documentElement.scrollWidth<=innerWidth"), true);
  if (screenshots) await b.shot(join(screenshots, "docs-mobile-light.png"));
  await b.click('document.querySelector(".docs-menu-toggle")');
  await until('document.querySelector(".docs-menu").open');
  await until('document.activeElement.id==="docs-filter"', "mobile finder receives focus");
  if (screenshots) await b.shot(join(screenshots, "docs-mobile-menu.png"));
  await b.key("Escape");
  assert.equal(await b.ev('document.querySelector(".docs-menu").open'), false);
  await b.click('document.querySelector(".docs-menu-toggle")');
  await clickLink("extensions/publishing/");
  assert.equal(await b.ev('document.querySelector(".docs-menu").open'), false);
  assert.equal(await b.ev("document.activeElement.tagName"), "H1");
  passed("mobile contents menu opens, focuses search, closes with Escape and closes after navigation");

  for (const width of [320, 768, 1024]) {
    await b.s("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
    await b.ev("new Promise(requestAnimationFrame)");
    assert.equal(await b.ev("document.documentElement.scrollWidth<=innerWidth"), true, `no horizontal overflow at ${width}px`);
  }
  passed("phone, tablet and compact desktop layouts stay within the viewport");

  await b.s("Emulation.setDeviceMetricsOverride", { width: 1440, height: 1000, deviceScaleFactor: 1, mobile: false });
  await clickLink("extensions/settings/");
  await b.ev('scrollTo(0,0);document.querySelector(".docs-nav").scrollTop=120');
  await b.ev("new Promise(requestAnimationFrame)");
  const reloadNav = await b.ev('document.querySelector(".docs-nav").scrollTop');
  await b.s("Page.reload");
  await until('!window.docsSentinel && document.querySelector(".docs-outline")');
  await at("extensions/settings/");
  assert.equal(await b.ev("scrollY"), 0);
  assert.ok(Math.abs((await b.ev('document.querySelector(".docs-nav").scrollTop')) - reloadNav) <= 1, "reload keeps the sidebar position within one CSS pixel");
  await b.ev('window.docsSentinel="persistent"');
  passed("reloading at the article top retains the sidebar's saved position");

  const beforeBookmark = requests.filter((r) => r.dest === "document").length;
  await b.s("Page.navigate", { url: url("cli/#agent-new") });
  await at("cli/agent/#agent-new");
  assert.equal(requests.filter((r) => r.dest === "document").length, beforeBookmark + 1);
  await b.ev('window.docsSentinel="persistent"');
  passed("direct legacy bookmarks resolve without a second document request");

  failOnce = `${base}docs/bars-and-attention/`;
  await b.ev('Array.from(document.querySelectorAll(".docs-nav a")).find(a=>a.pathname.endsWith("/docs/bars-and-attention/")).click()');
  await at("bars-and-attention/");
  assert.equal(await b.ev("window.docsSentinel ?? null"), null);
  passed("failed enhanced requests fall back to the complete static page");

  await b.click('document.querySelector(".site-head .brand")');
  await until(`location.href===${JSON.stringify(origin + base)} && document.readyState==="complete" && document.querySelector("[data-carousel]")`);
  assert.equal(await b.ev('document.querySelector(".docs-outline")'), null);
  passed("leaving docs uses native navigation and keeps the marketing page functional");

  await verifyDocsTables({ b, dist, base, origin, until, passed, screenshots });

  await verifyExtensions({ b, dist, base, origin, until, passed, screenshots });

  await b.s("Emulation.setScriptExecutionDisabled", { value: true });
  await b.s("Page.navigate", { url: url("quick-start/") });
  await until('document.readyState==="complete" && document.querySelector("article h1")?.textContent==="Quick start"');
  assert.equal(await b.ev('document.querySelector(".docs-nav a[aria-current=page]").pathname'), `${base}docs/quick-start/`);
  assert.equal(await b.ev('document.querySelector(".docs-sidebar details").open'), true);
  assert.equal(await b.ev('getComputedStyle(document.querySelector(".docs-filter")).display'), "none");
  passed("static HTML, active links and native contents remain available without JavaScript");
  assert.deepEqual(b.logs, [], "no browser script errors");
  console.log(`${checks} real-browser docs navigation checks passed (${base}).`);
} finally {
  if (browser) await browser.close().catch(() => {});
  chrome.kill("SIGTERM");
  await new Promise((resolve) => { if (chrome.exitCode !== null) resolve(); else chrome.once("exit", resolve); });
  server.closeAllConnections();
  await new Promise((r) => server.close(r));
  rmSync(profile, { recursive: true, force: true });
}
