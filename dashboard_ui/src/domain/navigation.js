import { tapOf } from "./pressActions.js";

// The ten layout slots change with the page. The bottom row and hardware
// assignments stay available on every page of the profile.
export function blockedFolder(pages, assignments, physical, extra, holds = {}) {
  // An unassigned wide key (btn:13) counts as Up: holding it goes up on the deck.
  const shared = ["page_prev", "home", "page_next", holds["btn:13"] ? "" : "up"].map((fallback, i) =>
    assignments[`btn:${10 + i}`] ?? fallback);
  for (const i of [10, 11, 12, 13]) shared.push(holds[`btn:${i}`]);
  if (extra) {
    for (const slot of ["phys:0", "phys:1", "knob:0:press", "knob:1:press", "knob:2:press"])
      shared.push(physical[slot]);
  }
  if (shared.some(id => ["up", "home", "page:0"].includes(id))) return null;

  function visit(root) {
    for (const folder of root.flat().filter(key => key?.pages)) {
      const n = folder.pages.length;
      const incoming = Array.from({ length: n }, () => []);
      const safe = new Set();
      folder.pages.forEach((page, i) => {
        const has = id => shared.includes(id) || page.some(k => tapOf(k) === id || k?.long_press === id);
        // page:0 (go to the home) leaves the folder like Home does.
        if (has("up") || has("home") || has("page:0")) safe.add(i);
        if (i > 0 && has("page_prev")) incoming[i - 1].push(i);
        if (i + 1 < n && has("page_next")) incoming[i + 1].push(i);
      });
      // Set iteration also visits newly discovered predecessors.
      for (const i of safe) for (const from of incoming[i]) safe.add(from);
      const trapped = folder.pages.findIndex((_, i) => !safe.has(i));
      if (trapped >= 0) return { name: folder.name, page: trapped + 1 };
      const nested = visit(folder.pages);
      if (nested) return nested;
    }
    return null;
  }
  return visit(pages);
}
