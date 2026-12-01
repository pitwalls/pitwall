import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";

const site = resolve(import.meta.dirname, "..");
export const catalog = JSON.parse(readFileSync(resolve(site, "extensions/catalog.json"), "utf8"));
export const extensions = catalog.extensions;
const escape = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
export const extensionPath = (id) => `extensions/${id}/`;
const imagePrefix = (e) => e.imagePath ?? `/docs/extensions/images/seed-tiles/${e.image}`;
const picture = (e) => `<img class="extension-dark" src="${imagePrefix(e)}-dark.png" alt="${escape(e.name)} in Pitwall, dark theme" loading="lazy" decoding="async" /><img class="extension-light" src="${imagePrefix(e)}-light.png" alt="${escape(e.name)} in Pitwall, light theme" loading="lazy" decoding="async" />`;
function card(e) {
  return `<article class="extension-card" data-extension-card data-category="${escape(e.category)}" data-search="${escape([e.name, e.description, e.tagline, e.category].join(" ").toLowerCase())}">
    <a class="extension-shot" href="/${extensionPath(e.id)}" aria-label="Explore ${escape(e.name)}">${picture(e)}</a>
    <div class="extension-copy"><p class="extension-purpose">${escape(e.category)} · v${escape(e.version)}</p>
    <h2><a href="/${extensionPath(e.id)}">${escape(e.name)} <span aria-hidden="true">↗</span></a></h2>
    <p>${escape(e.description)}</p><p class="extension-publisher">By Pitwall · ${escape(e.license)}</p></div></article>`;
}
function directory() {
  const categories = [...new Set(extensions.map((e) => e.category))].sort();
  return `<header class="directory-heading"><p class="label">Extensions <span class="extension-preview">Preview</span></p>
    <h1>Make Pitwall yours.</h1><p>Add tools to the workspace you already use. Architecture and Terraform diagrams, notes and an inbox for your agents, all beside their terminals.</p>
    <a class="btn" href="/docs/extensions/quick-start/">Build an extension <span aria-hidden="true">↗</span></a></header>
    <section class="directory-list" aria-labelledby="directory-h" data-extension-directory>
    <div class="directory-toolbar"><h2 id="directory-h">Explore extensions</h2><form class="extension-filters" hidden role="search" action="/extensions/" method="get">
    <label>Search extensions<input type="search" name="q" placeholder="Search extensions…" autocomplete="off" /></label>
    <label>Category<select name="category"><option value="all">All categories</option>${categories.map((c) => `<option value="${escape(c)}">${escape(c)}</option>`).join("")}</select></label><button class="btn extension-filter-submit" type="submit">Search</button></form></div>
    <p class="extension-results" role="status" aria-live="polite">${extensions.length} extensions</p>
    <div class="extension-grid">${extensions.map(card).join("\n")}</div>
    <p class="extension-empty" hidden>No extensions match. Try another name or category. <button type="button" class="btn" data-reset-extension-filters>Clear filters</button></p></section>
    <aside class="extensions-start"><div><h2>Install inside Pitwall.</h2><p>Open <strong>Settings → Extensions → Browse</strong>, choose an extension, and review its permissions before installing.</p></div><a class="btn btn-primary" href="/docs/extensions/settings/#browse">Installation guide →</a></aside>
    <p class="extensions-build">Want to share a tool? <a href="/docs/extensions/publishing/">Read the publishing guide →</a></p>`;
}
function detail(e) {
  return `<nav class="extension-breadcrumb" aria-label="Breadcrumb"><a href="/extensions/">Extensions</a><span aria-hidden="true">/</span><span>${escape(e.name)}</span></nav>
    <header class="extension-detail-heading"><p class="label">${escape(e.category)} <span class="extension-preview">Preview</span></p><h1>${escape(e.name)}</h1><p>${escape(e.tagline)}</p></header>
    <div class="extension-detail-grid"><div><div class="extension-shot extension-detail-shot">${picture(e)}</div>
    <section class="extension-about" aria-labelledby="about-h"><h2 id="about-h">About ${escape(e.name)}</h2><p>${escape(e.description)}.</p><ul>${e.features.map((f) => `<li>${escape(f)}</li>`).join("")}</ul>${e.setupNote ? `<p>${escape(e.setupNote)}</p>` : ''}<a href="${escape(e.guideUrl ?? `/docs/extensions/seed-tiles/#${e.guide}`)}">Read the full guide →</a></section>
    <section class="extension-about" aria-labelledby="permissions-h"><h2 id="permissions-h">Permissions</h2><p>Pitwall shows these requests before you allow the extension to run.</p><dl class="extension-permissions">${e.permissions.map((p) => `<div><dt><code>${escape(p.name)}</code></dt><dd>${escape(p.reason)}</dd></div>`).join("")}</dl></section></div>
    <aside class="extension-install"><h2>Get ${escape(e.name)}</h2><p>In Pitwall, open <strong>Settings → Extensions → Browse</strong>, turn off <strong>Verified only</strong> to include preview releases, then search for <strong>${escape(e.name)}</strong> and review the installation.</p><a class="btn btn-primary" href="/download/">Download Pitwall →</a><a href="/docs/extensions/settings/#browse">Installation guide</a>
    <dl><div><dt>Publisher</dt><dd>Pitwall</dd></div><div><dt>Version</dt><dd>${escape(e.version)}</dd></div><div><dt>Requires</dt><dd>Pitwall ${escape(e.requires)}</dd></div><div><dt>License</dt><dd>${escape(e.license)}</dd></div></dl><a href="${escape(e.repository)}">Source on GitHub ↗</a></aside></div>`;
}
export function renderExtensions(html) {
  if (!html.includes("<!-- extension-content -->") && !html.includes("<!-- extension-detail:")) return html;
  const id = html.match(/<!-- extension-detail:([a-z0-9-]+) -->/)?.[1];
  const e = extensions.find((entry) => entry.id === id);
  if (id && !e) throw new Error(`Unknown extension: ${id}`);
  const title = e ? `${e.name} Extension for Pitwall | ${e.category}` : "Pitwall Extensions: Terraform, C4, Notes & Agention";
  const description = e ? `${e.description}. Explore features, permissions and installation for this Pitwall extension.` : "Explore native Pitwall extensions for Terraform infrastructure, C4 architecture diagrams, notes and agent questions. Find a tool or build your own.";
  return html.replace("<!-- extension-title -->", escape(title)).replace("<!-- extension-description -->", escape(description)).replace(/<!-- extension-(?:content|detail:[a-z0-9-]+) -->/, e ? detail(e) : directory());
}
export function writeExtensionPages() {
  const template = readFileSync(resolve(site, "extensions/index.html"), "utf8");
  return Object.fromEntries(extensions.map((e) => {
    const file = resolve(site, extensionPath(e.id), "index.html");
    mkdirSync(resolve(site, extensionPath(e.id)), { recursive: true });
    writeFileSync(file, template.replace("<!-- extension-content -->", `<!-- extension-detail:${e.id} -->`));
    return [`extension-${e.id}`, file];
  }));
}
export function extensionSchema(path, pagesUrl) {
  const url = new URL(path, pagesUrl).href;
  const listUrl = new URL("extensions/", pagesUrl).href;
  if (path === "extensions/") return { "@context": "https://schema.org", "@type": "CollectionPage", name: "Pitwall Extensions", url, mainEntity: { "@type": "ItemList", numberOfItems: extensions.length, itemListElement: extensions.map((e, i) => ({ "@type": "ListItem", position: i + 1, name: e.name, url: new URL(extensionPath(e.id), pagesUrl).href })) } };
  const e = extensions.find((e) => path === extensionPath(e.id));
  if (!e) return null;
  return { "@context": "https://schema.org", "@graph": [{ "@type": "SoftwareApplication", name: e.name, description: e.description, url, applicationCategory: "DeveloperApplication", applicationSubCategory: "Pitwall extension", operatingSystem: "macOS, Linux, Windows", softwareVersion: e.version, softwareRequirements: `Pitwall ${e.requires}`, license: "https://www.apache.org/licenses/LICENSE-2.0", codeRepository: e.repository, image: new URL(`${imagePrefix(e).slice(1)}-light.png`, pagesUrl).href }, { "@type": "BreadcrumbList", itemListElement: [{ "@type": "ListItem", position: 1, name: "Extensions", item: listUrl }, { "@type": "ListItem", position: 2, name: e.name, item: url }] }] };
}

export function extensionSocialImage(path) {
  const e = extensions.find((entry) => path === extensionPath(entry.id));
  if (!e) return null;
  const pathName = `${imagePrefix(e).slice(1)}-light.png`;
  const local = e.imagePath ? resolve(site, "public", pathName) : resolve(site, "../docs/reference/extensions/images/seed-tiles", `${e.image}-light.png`);
  const png = readFileSync(local);
  return { path: pathName, width: png.readUInt32BE(16), height: png.readUInt32BE(20), alt: `${e.name} running as a native Pitwall extension` };
}
