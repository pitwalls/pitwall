// Progressive navigation for the static docs. Only the article changes; the
// header, sidebar, search and their scroll positions survive. Every URL remains
// a complete HTML page when scripts or the network enhancement are unavailable.
export function setupDocsNavigation(base) {
  const main = document.querySelector("main.docs");
  if (!main) return;
  const wrap = main.querySelector(".docs-wrap");
  const sidebar = wrap.querySelector(".docs-sidebar");
  const nav = sidebar.querySelector(".docs-nav");
  const menu = sidebar.querySelector(".docs-menu");
  const input = sidebar.querySelector("input[type=search]");
  const mobile = matchMedia("(max-width: 980px)");
  const docsRoot = new URL(`${base}docs/`, location.origin);
  const isDocs = (url) => url.origin === location.origin && url.pathname.startsWith(docsRoot.pathname);
  const pageKey = (url) => url.pathname + url.search;
  const positions = new Map();
  // Keep only scroll coordinates across a real reload or a visit outside docs.
  // Browser reload snapshots history before pagehide's replaceState on some
  // engines; a session checkpoint avoids resetting the reader to an old position.
  const scrollKey = "pitwall-docs-scroll";
  try {
    const saved = JSON.parse(sessionStorage.getItem(scrollKey) ?? "[]");
    if (Array.isArray(saved)) for (const item of saved.slice(-50)) {
      if (Array.isArray(item) && typeof item[0] === "string" && ["x", "y", "nav"].every((k) => Number.isFinite(item[1]?.[k]))) positions.set(item[0], item[1]);
    }
  } catch { /* storage unavailable: in-document history still works */ }
  const pages = new Map();
  let renderedURL = new URL(location.href);
  const entryId = () => globalThis.crypto?.randomUUID?.() ?? `${Date.now()}-${Math.random()}`;
  let currentId = history.state?.pitwallDocs?.id ?? entryId();
  const initialScroll = positions.get(currentId) ?? history.state?.pitwallDocs?.scroll;
  let controller;
  let sequence = 0;
  let headingFrame = 0;
  let tableObserver;

  const status = document.createElement("div");
  status.className = "docs-status";
  status.setAttribute("role", "status");
  status.setAttribute("aria-live", "polite");
  document.body.append(status);
  const outline = document.createElement("aside");
  outline.className = "docs-outline";
  wrap.append(outline);
  const capture = () => ({ x: scrollX, y: scrollY, nav: nav.scrollTop });
  const state = (id, scroll) => ({ ...history.state, pitwallDocs: { id, scroll } });
  const remember = () => {
    const scroll = capture();
    positions.set(currentId, scroll);
    history.replaceState(state(currentId, scroll), "");
  };
  const oldRestoration = history.scrollRestoration;
  history.scrollRestoration = "manual";
  addEventListener("pagehide", () => {
    // Persist one checkpoint, not a History API call for every scroll event.
    remember();
    try { sessionStorage.setItem(scrollKey, JSON.stringify([...positions].slice(-50))); }
    catch { /* storage unavailable */ }
    history.scrollRestoration = oldRestoration;
  });
  addEventListener("pageshow", () => { history.scrollRestoration = "manual"; });
  history.replaceState(state(currentId, history.state?.pitwallDocs?.scroll ?? capture()), "");

  const resizeMenu = () => { menu.open = !mobile.matches; };
  resizeMenu();
  mobile.addEventListener("change", resizeMenu);
  menu.addEventListener("toggle", () => {
    if (mobile.matches && menu.open) input.focus({ preventScroll: true });
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && mobile.matches && menu.open) {
      menu.open = false;
      menu.querySelector("summary").focus();
    }
    if (event.key !== "/" || event.ctrlKey || event.metaKey || event.altKey || event.target.closest("input, textarea, select, [contenteditable]")) return;
    event.preventDefault();
    menu.open = true;
    input.focus({ preventScroll: true });
  });
  let beforeFilter = null;
  input.addEventListener("input", () => {
    const query = input.value.trim().toLocaleLowerCase();
    if (query && !beforeFilter) beforeFilter = new Map([...nav.querySelectorAll("details")].map((d) => [d, d.open]));
    for (const group of nav.querySelectorAll(".docs-nav-group")) {
      for (const item of group.querySelectorAll("li")) {
        const matches = [...item.querySelectorAll("a")].some((a) => a.textContent.toLocaleLowerCase().includes(query));
        item.hidden = !matches;
      }
      for (const details of group.querySelectorAll("details")) details.open = query ? true : beforeFilter?.get(details) ?? details.open;
      group.hidden = ![...group.querySelectorAll("li")].some((li) => !li.hidden);
    }
    sidebar.querySelector(".docs-no-results").hidden = [...nav.querySelectorAll(".docs-nav-group")].some((g) => !g.hidden);
    if (!query) {
      beforeFilter = null;
      updateNavigation(renderedURL);
    }
  });

  function updateNavigation(url) {
    let selected;
    for (const link of nav.querySelectorAll("a")) {
      const active = new URL(link.href).pathname === url.pathname.replace(/index\.html$/, "");
      link.toggleAttribute("aria-current", active);
      if (active) {
        link.setAttribute("aria-current", "page");
        selected = link;
        const family = link.closest("details[data-nav-family]");
        if (family) family.open = true;
      }
    }
    sidebar.querySelector("[data-docs-current]").textContent = selected?.textContent ?? "Documentation";
  }

  function updateOutline() {
    const headings = [...wrap.querySelectorAll("article h2[id]")];
    outline.replaceChildren();
    if (!headings.length) return;
    const label = document.createElement("p");
    label.className = "docs-outline-title";
    label.textContent = "On this page";
    const links = document.createElement("nav");
    links.setAttribute("aria-label", "On this page");
    for (const heading of headings) {
      const a = document.createElement("a");
      a.href = `#${encodeURIComponent(heading.id)}`;
      a.textContent = heading.textContent;
      links.append(a);
    }
    outline.append(label, links);
    markHeading();
  }
  function updateTables() {
    tableObserver?.disconnect();
    for (const old of wrap.querySelectorAll(".docs-table-hint")) old.remove();
    const tables = [...wrap.querySelectorAll("article .table-scroll")].map((region) => {
      const hint = document.createElement("p");
      hint.className = "docs-table-hint";
      // The focusable region already announces horizontal scrolling to AT.
      hint.setAttribute("aria-hidden", "true");
      hint.textContent = "Scroll horizontally to see all columns.";
      region.before(hint);
      return { region, hint };
    });
    const measure = () => {
      for (const { region, hint } of tables) hint.hidden = region.scrollWidth <= region.clientWidth + 1;
    };
    tableObserver = new ResizeObserver(measure);
    for (const { region } of tables) {
      tableObserver.observe(region);
      if (region.querySelector("table")) tableObserver.observe(region.querySelector("table"));
    }
    measure();
  }
  function markHeading() {
    headingFrame = 0;
    const headings = [...wrap.querySelectorAll("article h2[id]")];
    const active = headings.filter((h) => h.getBoundingClientRect().top <= 150).at(-1) ?? headings[0];
    for (const link of outline.querySelectorAll("a")) {
      if (link.hash === `#${encodeURIComponent(active?.id)}`) link.setAttribute("aria-current", "location");
      else link.removeAttribute("aria-current");
    }
  }
  addEventListener("scroll", () => {
    positions.set(currentId, capture());
    if (!headingFrame) headingFrame = requestAnimationFrame(markHeading);
  }, { passive: true });
  nav.addEventListener("scroll", () => positions.set(currentId, capture()), { passive: true });

  const fragment = (doc, hash) => {
    try { return hash ? doc.getElementById(decodeURIComponent(hash.slice(1))) : null; }
    catch { return null; }
  };
  function movedTarget(doc, url) {
    if (!url.hash || fragment(doc, url.hash)) return null;
    try {
      const map = JSON.parse(doc.getElementById("moved-anchors")?.textContent ?? "{}");
      const to = map[decodeURIComponent(url.hash.slice(1))];
      if (!to) return null;
      const target = new URL(to, url);
      return isDocs(target) ? target : null;
    } catch { return null; }
  }
  async function load(url, signal) {
    const key = pageKey(url);
    if (key === pageKey(renderedURL)) return document;
    let html = pages.get(key);
    if (!html) {
      const response = await fetch(key, { signal, headers: { Accept: "text/html" } });
      if (!response.ok || !isDocs(new URL(response.url)) || !response.headers.get("content-type")?.includes("text/html")) throw new Error("not a docs page");
      html = await response.text();
      const parsed = new DOMParser().parseFromString(html, "text/html");
      if (!parsed.querySelector("main.docs article.prose")) throw new Error("not a docs page");
      if (pages.size >= 20) pages.delete(pages.keys().next().value);
      pages.set(key, html);
    }
    return new DOMParser().parseFromString(html, "text/html");
  }
  function metadata(doc) {
    document.title = doc.title;
    for (const selector of ['meta[name="description"]', 'link[rel="canonical"]', 'meta[property^="og:"]', 'meta[name^="twitter:"]']) {
      const existing = [...document.head.querySelectorAll(selector)];
      const incoming = [...doc.head.querySelectorAll(selector)];
      for (const node of existing) node.remove();
      for (const node of incoming) document.head.append(document.importNode(node, true));
    }
    // Header controls keep their event listeners and their native links.
    for (const link of document.querySelectorAll(".site-nav a")) {
      const other = [...doc.querySelectorAll(".site-nav a")].find((a) => a.getAttribute("href") === link.getAttribute("href"));
      if (other?.hasAttribute("aria-current")) link.setAttribute("aria-current", other.getAttribute("aria-current"));
      else link.removeAttribute("aria-current");
    }
  }
  function scrollToTarget(url, restore) {
    if (restore) {
      scrollTo({ left: restore.x, top: restore.y, behavior: "instant" });
      nav.scrollTop = restore.nav;
      return;
    }
    const target = fragment(document, url.hash);
    if (target) target.scrollIntoView({ block: "start", behavior: "instant" });
    else if (!url.hash) scrollTo({ top: 0, left: 0, behavior: "instant" });
  }
  async function navigate(requested, { pop = false, entry, replace = false } = {}) {
    const ticket = ++sequence;
    controller?.abort();
    controller = new AbortController();
    const { signal } = controller;
    let url = new URL(requested);
    main.setAttribute("aria-busy", "true");
    document.documentElement.setAttribute("data-docs-loading", "");
    status.textContent = "Loading page…";
    try {
      let doc;
      for (let i = 0; i < 5; i++) {
        doc = await load(url, signal);
        const moved = movedTarget(doc, url);
        if (!moved) break;
        url = moved;
        if (i === 4) throw new Error("too many moved anchors");
      }
      if (ticket !== sequence) return;
      const navScroll = nav.scrollTop;
      if (!pop) remember();
      const nextId = pop ? entry?.id ?? entryId() : replace ? currentId : entryId();
      const restore = pop ? positions.get(nextId) ?? entry?.scroll : null;
      const nextState = state(nextId, restore ?? { x: 0, y: 0, nav: navScroll });
      if (pop || replace) history.replaceState(nextState, "", url);
      else history.pushState(nextState, "", url);
      currentId = nextId;
      if (doc !== document) {
        const article = document.importNode(doc.querySelector("main.docs article.prose"), true);
        // Data maps stay available, but no fetched script is executed.
        for (const script of article.querySelectorAll('script:not([type="application/json"])')) script.remove();
        wrap.querySelector("article.prose").replaceWith(article);
        metadata(doc);
      }
      renderedURL = url;
      updateNavigation(url);
      updateOutline();
      updateTables();
      nav.scrollTop = navScroll;
      if (mobile.matches) menu.open = false;
      scrollToTarget(url, restore);
      if (!pop) {
        const focus = fragment(document, url.hash) ?? wrap.querySelector("article h1");
        focus?.setAttribute("tabindex", "-1");
        focus?.focus({ preventScroll: true });
      }
      requestAnimationFrame(() => {
        if (ticket !== sequence) return;
        scrollToTarget(url, restore);
        positions.set(currentId, capture());
        markHeading();
      });
      status.textContent = `${wrap.querySelector("article h1")?.textContent ?? "Documentation"} loaded`;
      document.dispatchEvent(new CustomEvent("pitwall:docs-navigated", { detail: { url: url.href } }));
    } catch (error) {
      if (signal.aborted || ticket !== sequence) return;
      // A stale deployment, offline request or unexpected page falls back to
      // ordinary browser navigation. No broken empty article or trapped link.
      if (pop || replace) location.replace(url.href);
      else location.assign(url.href);
    } finally {
      if (ticket === sequence) {
        main.removeAttribute("aria-busy");
        document.documentElement.removeAttribute("data-docs-loading");
      }
    }
  }

  document.addEventListener("click", (event) => {
    const link = event.target.closest?.("a[href]");
    if (!link || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.altKey || event.shiftKey || link.hasAttribute("download") || (link.target && link.target !== "_self") || link.hasAttribute("data-no-docs-navigation")) return;
    const url = new URL(link.href);
    if (!isDocs(url)) return;
    event.preventDefault();
    if (url.href === renderedURL.href && !movedTarget(document, url)) {
      if (mobile.matches) menu.open = false;
      const target = fragment(document, url.hash);
      if (target) {
        scrollToTarget(url, null);
        target.setAttribute("tabindex", "-1");
        target.focus({ preventScroll: true });
      }
      return;
    }
    void navigate(url);
  });
  // Native fragment/address-bar changes emit popstate too. Their null state
  // becomes a fresh entry ID; later traversals recover its saved coordinates.
  addEventListener("popstate", (event) => {
    positions.set(currentId, capture());
    if (!isDocs(new URL(location.href))) return;
    void navigate(new URL(location.href), { pop: true, entry: event.state?.pitwallDocs });
  });
  // Address-bar changes and old bookmarks retain the same anchor contract.
  addEventListener("hashchange", () => {
    const moved = movedTarget(document, new URL(location.href));
    if (moved) void navigate(moved, { replace: true });
  });
  updateNavigation(renderedURL);
  updateOutline();
  updateTables();
  const moved = movedTarget(document, renderedURL);
  if (moved) void navigate(moved, { replace: true });
  else {
    if (!initialScroll) {
      const selected = nav.querySelector('[aria-current="page"]');
      if (selected) {
        const box = selected.getBoundingClientRect();
        const bounds = nav.getBoundingClientRect();
        if (box.bottom > bounds.bottom || box.top < bounds.top) nav.scrollTop += box.top - bounds.top - bounds.height / 2;
      }
    }
    requestAnimationFrame(() => scrollToTarget(renderedURL, initialScroll ?? null));
  }
}
