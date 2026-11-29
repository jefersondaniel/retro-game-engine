// Load Zola's local index only when a reader searches; navigation works without it.
(() => {
  // The site may sit under a subpath; the index files sit beside this script.
  const siteRoot = new URL(".", document.currentScript.src);
  const input = document.getElementById("docs-search");
  const results = document.getElementById("search-results");
  const status = document.getElementById("search-status");
  let indexPromise;
  let generation = 0;
  function script(src) {
    return new Promise((resolve, reject) => {
      const element = document.createElement("script");
      element.src = src;
      element.onload = resolve;
      element.onerror = reject;
      document.head.append(element);
    });
  }
  async function search() {
    const request = ++generation;
    const query = input.value.trim();
    results.replaceChildren();
    status.textContent = "";
    if (!query) return;
    status.textContent = "Loading search…";
    try {
      indexPromise ||= Promise.all([
        script(new URL("elasticlunr.min.js", siteRoot)), script(new URL("search_index.en.js", siteRoot)),
      ]).then(() => window.elasticlunr.Index.load(window.searchIndex)).catch((error) => {
        indexPromise = undefined;
        throw error;
      });
      const index = await indexPromise;
      if (request !== generation) return;
      const matches = index.search(query, { expand: true, fields: { title: { boost: 2 }, body: { boost: 1 } } }).slice(0, 8);
      status.textContent = matches.length ? `${matches.length} results` : "No matching pages.";
      for (const match of matches) {
        const document = index.documentStore.getDoc(match.ref);
        const item = window.document.createElement("li");
        const link = window.document.createElement("a");
        const target = new URL(match.ref, window.location.href);
        // The generated index uses the deployment base URL; keep local previews local.
        link.href = target.pathname + target.hash;
        link.textContent = document.title;
        item.append(link);
        results.append(item);
      }
    } catch (_) {
      if (request === generation) status.textContent = "Search could not load. Use the navigation links below.";
    }
  }
  let timer;
  input.addEventListener("input", () => {
    ++generation;
    clearTimeout(timer);
    timer = setTimeout(search, 150);
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") { clearTimeout(timer); input.value = ""; search(); }
  });
  for (const link of document.querySelectorAll(".docs-sidebar a, .site-header nav a")) {
    if (new URL(link.href).pathname === location.pathname) link.setAttribute("aria-current", "page");
  }
})();
