// Render every built documentation table under the real docs layout. In
// addition, exercise the reported Grants table through actual keyboard/touch
// scrolling rather than relying only on computed CSS properties.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

function grantsSnapshot() {
  const table = [...document.querySelectorAll("article table")].find((t) => t.tHead?.rows[0].cells[2]?.textContent === "Starts");
  const region = table.closest(".table-scroll");
  const lines = (cell) => {
    const range = document.createRange();
    range.selectNodeContents(cell);
    return new Set([...range.getClientRects()].filter((r) => r.width && r.height).map((r) => Math.round(r.y))).size;
  };
  return {
    headers: [...table.tHead.rows[0].cells].map((cell) => ({ text: cell.textContent, width: cell.clientWidth, lines: lines(cell) })),
    statuses: [...table.tBodies[0].rows].map((row) => ({ text: row.cells[2].textContent, lines: lines(row.cells[2]) })),
    tableWidth: table.getBoundingClientRect().width,
    regionWidth: region.clientWidth,
    pageOverflow: document.documentElement.scrollWidth > innerWidth,
    hintVisible: region.previousElementSibling?.matches(".docs-table-hint:not([hidden])"),
    accessible: region.tabIndex === 0 && region.getAttribute("role") === "region" && region.getAttribute("aria-label").includes("scroll"),
  };
}

function auditTables() {
  const failures = [];
  const tables = [...document.querySelectorAll("article table")];
  const range = document.createRange();
  let codes = 0;
  let scrolling = 0;
  const splitAcrossLines = (rects) => {
    const boxes = [...rects].filter((r) => r.width > 0 && r.height > 0);
    return boxes.length > 1 && Math.max(...boxes.map((r) => r.y)) - Math.min(...boxes.map((r) => r.y)) > 2;
  };
  for (const table of tables) {
    const source = table.closest("[data-table-source]").dataset.tableSource;
    const region = table.closest(".table-scroll");
    const add = (message) => { if (failures.length < 12) failures.push(`${source}: ${message}`); };
    if (!region || region.tabIndex !== 0 || region.getAttribute("role") !== "region") add("table needs a focusable scroll region");
    if (region && !["auto", "scroll"].includes(getComputedStyle(region).overflowX)) add("table cannot scroll horizontally");
    if (region?.scrollWidth > region?.clientWidth + 1) scrolling++;
    for (const cell of table.querySelectorAll("th, td")) {
      if (!cell.getClientRects().length) continue; // a deliberately hidden example detail column
      const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
      for (let node; (node = walker.nextNode());) {
        if (node.parentElement.closest("code")) continue;
        for (const word of node.data.matchAll(/\p{L}{3,}/gu)) {
          range.setStart(node, word.index);
          range.setEnd(node, word.index + word[0].length);
          if (splitAcrossLines(range.getClientRects())) add(`word split inside a cell: ${word[0]}`);
        }
      }
      for (const code of cell.querySelectorAll("code")) {
        range.selectNodeContents(code);
        if (splitAcrossLines(range.getClientRects())) add(`code identifier/command split: ${code.textContent}`);
        codes++;
      }
    }
  }
  return { tables: tables.length, codes, scrolling, failures, pageOverflow: document.documentElement.scrollWidth > innerWidth };
}

export async function verifyDocsTables({ b, dist, base, origin, until, passed, screenshots }) {
  const grantsURL = `${origin}${base}docs/extensions/permissions/#the-grants`;
  await b.s("Page.navigate", { url: grantsURL });
  await until(`location.href===${JSON.stringify(grantsURL)} && document.querySelector(".docs-outline")`);
  await b.ev("document.fonts.ready");
  for (const theme of ["light", "dark"]) {
    await b.s("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
    for (const width of [1440, 1024, 768, 390, 320]) {
      await b.s("Emulation.setDeviceMetricsOverride", { width, height: 1000, deviceScaleFactor: 1, mobile: false });
      await b.ev('new Promise(requestAnimationFrame).then(()=>document.getElementById("the-grants").scrollIntoView())');
      if (screenshots && [1440, 390].includes(width)) await b.shot(join(screenshots, `grants-${width}-${theme}.png`));
      const measured = await b.ev(`(${grantsSnapshot.toString()})()`);
      assert.deepEqual(measured.headers.map((h) => h.text), ["Permission", "Gives", "Starts", "Risk"]);
      assert.ok(measured.headers.every((h) => h.lines === 1), `Grants headers stay on one line at ${width}px/${theme}: ${JSON.stringify(measured.headers)}`);
      assert.ok(measured.statuses.every((s) => s.lines === 1), `Grants status words stay intact at ${width}px/${theme}`);
      assert.equal(measured.pageOverflow, false, `${width}px/${theme}: no page-level horizontal overflow`);
      assert.equal(measured.accessible, true);
      const overflows = measured.tableWidth > measured.regionWidth + 1;
      assert.equal(measured.hintVisible, overflows, "a visible cue accompanies overflowing tables");
      if (width <= 390) {
        assert.ok(overflows, "phone scrolls the full table instead of compressing columns");
        await b.ev('document.querySelector("article .table-scroll").scrollLeft=10000');
        if (screenshots) await b.shot(join(screenshots, `grants-${width}-${theme}-scrolled.png`));
      }
    }
  }
  passed("exact Grants table keeps headers/status words readable across desktop/phone widths and both themes");

  await b.s("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: false });
  await b.ev('document.getElementById("the-grants").scrollIntoView();document.querySelector("article .table-scroll").scrollLeft=0;document.querySelector("article .table-scroll").focus({preventScroll:true})');
  await b.key("ArrowRight", { code: "ArrowRight", vk: 39 });
  await until('document.querySelector("article .table-scroll").scrollLeft>0', "keyboard arrows scroll the focused table");
  await b.ev('document.querySelector("article .table-scroll").scrollLeft=0;document.activeElement.blur()');
  await b.s("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
  const box = await b.ev('(()=>{const r=document.querySelector("article .table-scroll").getBoundingClientRect();return {x:r.left+r.width*0.7,y:r.top+30}})()');
  await b.s("Input.synthesizeScrollGesture", { x: box.x, y: box.y, xDistance: -180, yDistance: 0, speed: 500, preventFling: true, gestureSourceType: "touch" });
  await until('document.querySelector("article .table-scroll").scrollLeft>0', "touch pans the table");
  assert.equal(await b.ev("scrollX"), 0, "horizontal gestures stay inside the table");
  await b.s("Emulation.setTouchEmulationEnabled", { enabled: false });
  passed("overflowing tables support keyboard arrows and touch panning without moving the page horizontally");

  const root = join(dist, "docs");
  const pages = readdirSync(root, { recursive: true }).filter((p) => p.endsWith(".html") && readFileSync(join(root, p), "utf8").includes("<table"));
  const expected = pages.reduce((n, p) => n + (readFileSync(join(root, p), "utf8").match(/<table\b/g)?.length ?? 0), 0);
  const loaded = await b.ev(`(async()=>{
    const pages=${JSON.stringify(pages)};
    const sets=await Promise.all(pages.map(async path=>{
      const response=await fetch(${JSON.stringify(origin + base + "docs/")}+path);
      const doc=new DOMParser().parseFromString(await response.text(),"text/html");
      return {path,regions:[...doc.querySelectorAll("main.docs article .table-scroll")]};
    }));
    const article=document.querySelector("main.docs article");article.replaceChildren();
    for(const {path,regions} of sets){
      const section=document.createElement("section");section.dataset.tableSource=path;
      for(const region of regions)section.append(document.importNode(region,true));
      article.append(section);
    }
    return article.querySelectorAll("table").length;
  })()`);
  assert.equal(loaded, expected, "every built documentation table is included in the audit");
  for (const theme of ["light", "dark"]) {
    await b.s("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
    for (const width of [1440, 320]) {
      await b.s("Emulation.setDeviceMetricsOverride", { width, height: 1000, deviceScaleFactor: 1, mobile: false });
      await b.ev("new Promise(requestAnimationFrame)");
      const audit = await b.ev(`(${auditTables.toString()})()`);
      assert.equal(audit.tables, expected);
      assert.deepEqual(audit.failures, [], `all docs tables at ${width}px/${theme}`);
      assert.equal(audit.pageOverflow, false, `all docs tables remain contained at ${width}px/${theme}`);
      assert.ok(audit.codes > 100, "audit includes real code IDs, commands and hostnames");
      console.log(`  ${audit.tables} tables from ${pages.length} docs pages; ${audit.codes} code spans; ${width}px/${theme}`);
    }
  }
  passed("every built docs table keeps words/code readable and contains horizontal overflow");
}
