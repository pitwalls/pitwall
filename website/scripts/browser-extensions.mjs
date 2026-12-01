import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { extensions, extensionPath } from "./extensions.mjs";
import { PAGES_URL } from "../site.config.js";

export async function verifyExtensions({ b, dist, base, origin, until, passed, screenshots }) {
  const sitemap = readFileSync(join(dist, "sitemap.xml"), "utf8");
  for (const path of ["extensions/", ...extensions.map((e) => extensionPath(e.id))]) {
    const html = readFileSync(join(dist, path, "index.html"), "utf8");
    const canonical = new URL(path, PAGES_URL).href;
    assert.equal((html.match(/rel="canonical"/g) ?? []).length, 1);
    assert.ok(html.includes(`href="${canonical}"`));
    assert.ok(html.includes(`property="og:url" content="${canonical}"`));
    assert.ok(sitemap.includes(`<loc>${canonical}</loc>`));
    assert.ok(!html.includes("<!-- extension-"), "all extension content is rendered at build time");
    const schemas = [...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)].map((m) => JSON.parse(m[1]));
    assert.equal(schemas.length, 1);
    if (path === "extensions/") {
      assert.equal(schemas[0]["@type"], "CollectionPage");
      assert.equal(schemas[0].mainEntity.itemListElement.length, extensions.length);
    } else {
      assert.equal(schemas[0]["@graph"][0].url, canonical);
      assert.equal(schemas[0]["@graph"][1]["@type"], "BreadcrumbList");
    }
  }
  passed("extension directory and detail pages have canonical/share URLs, structured data and sitemap entries");
  const url = `${origin}${base}extensions/`;
  const navigate = async (suffix = "") => {
    await b.s("Page.navigate", { url: url + suffix });
    await until('document.readyState==="complete" && document.querySelector("[data-extension-directory]") && !document.querySelector(".extension-filters").hidden');
  };
  const visible = () => b.ev('[...document.querySelectorAll("[data-extension-card]")].filter(e=>!e.hidden).length');
  const input = (q) => b.ev(`(()=>{const e=document.querySelector('input[name=q]');e.focus();e.value=${JSON.stringify(q)};e.dispatchEvent(new Event('input',{bubbles:true}))})()`);
  await navigate();
  assert.equal(await visible(), extensions.length);
  await b.ev('window.extensionSentinel="same-page"');
  const scroll = await b.ev('document.querySelector(".directory-list").scrollIntoView();scrollY');
  await input("nOtEs");
  assert.equal(await visible(), 1);
  assert.equal(await b.ev('document.activeElement.name'), "q");
  assert.equal(await b.ev('window.extensionSentinel'), "same-page");
  assert.ok(Math.abs(await b.ev('scrollY') - scroll) <= 1, "filtering preserves scroll");
  assert.equal(await b.ev('new URL(location.href).searchParams.get("q")'), "nOtEs");
  await b.ev('const c=document.querySelector("select[name=category]");c.value="Monitoring";c.dispatchEvent(new Event("change",{bubbles:true}))');
  assert.equal(await visible(), 0);
  assert.equal(await b.ev('document.querySelector(".extension-empty").hidden'), false);
  await b.click('document.querySelector("[data-reset-extension-filters]")');
  assert.equal(await visible(), extensions.length);
  assert.equal(await b.ev('location.search'), "");
  passed("extension search/category intersect without refresh, preserve focus/scroll and clear an empty state");
  await navigate("?q=notes&category=Productivity");
  assert.equal(await visible(), 1);
  await b.s("Page.reload");
  await until('document.readyState==="complete" && document.querySelector("input[name=q]")?.value==="notes"');
  assert.equal(await visible(), 1);
  passed("extension filters survive shareable URLs and reloads");
  await navigate();
  for (const width of [320, 390, 768, 1440]) {
    await b.s("Emulation.setDeviceMetricsOverride", { width, height: 1000, deviceScaleFactor: 1, mobile: false });
    await b.ev('new Promise(requestAnimationFrame)');
    assert.equal(await b.ev('document.documentElement.scrollWidth<=innerWidth'), true, `directory fits ${width}px: ${JSON.stringify(await b.ev('[...document.querySelectorAll("body *")].filter(e=>e.getBoundingClientRect().right>innerWidth+1).slice(0,12).map(e=>({tag:e.tagName,class:e.className,w:e.getBoundingClientRect().width,right:e.getBoundingClientRect().right}))'))}`);
    for (const theme of ["dark", "light"]) {
      await b.ev(`document.documentElement.dataset.theme=${JSON.stringify(theme)}`);
      assert.equal(await b.ev(`getComputedStyle(document.querySelector('.extension-${theme}')).display`), "block");
      assert.equal(await b.ev(`getComputedStyle(document.querySelector('.extension-${theme === "dark" ? "light" : "dark"}')).display`), "none");
      await b.sleep(250); // allow the existing theme color transition to settle
      if (screenshots && [390,1440].includes(width)) {
        await b.ev('scrollTo(0,0);document.querySelectorAll(".extension-shot img").forEach(i=>i.loading="eager");Promise.all([...document.images].map(i=>i.decode().catch(()=>{})))');
        await b.shot(join(screenshots, `extensions-${width}-${theme}.png`));
      }
    }
  }
  passed("extension directory and theme-matched screenshots fit phone, tablet and desktop layouts");
  for (const e of extensions) {
    await b.s("Page.navigate", { url: `${origin}${base}${extensionPath(e.id)}` });
    await until(`document.readyState==="complete" && document.querySelector("h1")?.textContent===${JSON.stringify(e.name)}`);
    for (const width of [320, 1440]) {
      await b.s("Emulation.setDeviceMetricsOverride", { width, height: 1000, deviceScaleFactor: 1, mobile: false });
      await b.ev('new Promise(requestAnimationFrame)');
      assert.equal(await b.ev('document.documentElement.scrollWidth<=innerWidth'), true, `${e.id} detail fits ${width}px`);
    }
    assert.ok(await b.ev('document.querySelector(".extension-permissions").children.length') > 0);
    if (screenshots) await b.shot(join(screenshots, `extension-${e.id}-detail.png`));
  }
  passed("every extension detail page shows installation and actual permissions at narrow/wide widths");
  await b.s("Page.navigate", { url: `${origin}${base}` });
  await until('document.readyState==="complete" && document.querySelector("#extensions")');
  assert.equal(await b.ev('document.querySelectorAll("#extensions .extension-card").length'), extensions.length);
  for (const width of [1440, 1000, 768, 390, 320]) {
    await b.s("Emulation.setDeviceMetricsOverride", { width, height: 1000, deviceScaleFactor: 1, mobile: false });
    await b.ev('document.querySelector("#extensions").scrollIntoView();new Promise(requestAnimationFrame)');
    assert.equal(await b.ev('document.documentElement.scrollWidth<=innerWidth'), true, `landing showcase fits ${width}px`);
    if (screenshots && [1440, 390].includes(width)) for (const theme of ["dark", "light"]) {
      await b.ev(`document.documentElement.dataset.theme=${JSON.stringify(theme)};document.querySelectorAll("#extensions img").forEach(i=>i.loading="eager");Promise.all([...document.querySelectorAll("#extensions img")].map(i=>i.decode().catch(()=>{})))`);
      await b.sleep(250);
      await b.shot(join(screenshots, `landing-extensions-${width}-${theme}.png`));
    }
  }
  passed("landing extension showcase and navigation stay within phone/tablet/desktop widths");
  await b.s("Emulation.setScriptExecutionDisabled", { value: true });
  await b.s("Page.navigate", { url });
  await until(`document.readyState==="complete" && document.querySelectorAll("[data-extension-card]").length===${extensions.length}`);
  assert.equal(await b.ev('[...document.querySelectorAll("[data-extension-card]")].filter(e=>getComputedStyle(e).display!=="none").length'), extensions.length);
  assert.equal(await b.ev('document.querySelector(".extension-filters").hidden'), true);
  await b.s("Emulation.setScriptExecutionDisabled", { value: false });
  passed("extension listings remain complete and crawlable without JavaScript");
}
