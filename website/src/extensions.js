// Static HTML remains readable without scripts. Filtering changes the existing
// cards in place, preserving focus and scroll; URL state survives reload/back.
export function setupExtensionDirectory() {
  const directory = document.querySelector("[data-extension-directory]");
  if (!directory) return;
  const form = directory.querySelector("form");
  const search = form.elements.q;
  const category = form.elements.category;
  const cards = [...directory.querySelectorAll("[data-extension-card]")];
  const status = directory.querySelector(".extension-results");
  const empty = directory.querySelector(".extension-empty");
  form.hidden = false;
  form.querySelector("button[type=submit]").hidden = true;
  function filter(updateURL) {
    const q = search.value.trim().toLowerCase();
    const words = q.split(/\s+/).filter(Boolean);
    let count = 0;
    for (const card of cards) {
      card.hidden = !((category.value === "all" || category.value === card.dataset.category) && words.every((word) => card.dataset.search.includes(word)));
      if (!card.hidden) count++;
    }
    status.textContent = `${count} extension${count === 1 ? "" : "s"}${q || category.value !== "all" ? ` of ${cards.length}` : ""}`;
    empty.hidden = count > 0;
    if (updateURL) {
      const url = new URL(location.href);
      if (q) url.searchParams.set("q", search.value.trim()); else url.searchParams.delete("q");
      if (category.value !== "all") url.searchParams.set("category", category.value); else url.searchParams.delete("category");
      history.replaceState(history.state, "", url);
    }
  }
  function restore() {
    const params = new URL(location.href).searchParams;
    search.value = params.get("q") || "";
    const value = params.get("category") || "all";
    category.value = [...category.options].some((option) => option.value === value) ? value : "all";
    filter(false);
  }
  form.addEventListener("submit", (event) => { event.preventDefault(); filter(true); });
  search.addEventListener("input", () => filter(true));
  category.addEventListener("change", () => filter(true));
  directory.querySelector("[data-reset-extension-filters]").addEventListener("click", () => { search.value = ""; category.value = "all"; filter(true); search.focus(); });
  addEventListener("popstate", restore);
  restore();
}
