// The page's light or dark (SITE-3): as the system is set, unless the visitor picked the other with
// the light/dark button (#theme). The choice is the guide's own, mdBook's "mdbook-theme" (light, or
// coal for dark), so the guide follows it and its theme menu sets this page's. Picking the system's
// own forgets it. A classic script in the head, so the page is drawn in the right one from its first
// paint; it says "m2-theme" on the window when that changes, for what draws in the page's colours.
(() => {
  const root = document.documentElement;
  const system = matchMedia("(prefers-color-scheme: dark)");
  const KEY = "mdbook-theme";
  const read = () => {
    try {
      return localStorage.getItem(KEY);
    } catch {
      return null;
    }
  };
  // mdBook's dark themes; its others (light, rust) are light.
  const dark = (theme) => ["coal", "navy", "ayu"].includes(theme);
  // Held here too, so the button still works where the browser keeps nothing.
  let choice = read();
  const shown = () => (choice === null ? (system.matches ? "dark" : "light") : dark(choice) ? "dark" : "light");

  function apply() {
    const now = shown();
    if (choice === null) delete root.dataset.theme;
    else root.dataset.theme = now;
    for (const m of document.querySelectorAll('meta[name="theme-color"]')) {
      const own = m.media.includes("dark") ? "#000000" : "#ffffff";
      m.content = choice === null ? own : now === "dark" ? "#000000" : "#ffffff";
    }
    const button = document.getElementById("theme");
    if (button) {
      button.setAttribute("aria-pressed", String(now === "dark"));
      button.title = now === "dark" ? "Light mode" : "Dark mode";
    }
    dispatchEvent(new Event("m2-theme"));
  }

  apply();
  system.addEventListener("change", apply);
  // The guide in another tab changed it.
  addEventListener("storage", (e) => {
    if (e.key !== KEY && e.key !== null) return;
    choice = read();
    apply();
  });
  document.addEventListener("DOMContentLoaded", () => {
    const button = document.getElementById("theme");
    if (!button) return;
    button.hidden = false;
    apply();
    button.addEventListener("click", () => {
      const want = shown() === "dark" ? "light" : "dark";
      choice = want === (system.matches ? "dark" : "light") ? null : want === "dark" ? "coal" : "light";
      try {
        if (choice === null) localStorage.removeItem(KEY);
        else localStorage.setItem(KEY, choice);
      } catch {
        // Kept for this page only.
      }
      apply();
    });
  });
})();
