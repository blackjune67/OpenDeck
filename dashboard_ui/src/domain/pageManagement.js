import { deletionScope } from "./folderTrash.js";
import { reservedSlot } from "./folderTransfer.js";

const parentAt = (pages, path) =>
  path.reduce((parent, [p, i]) => parent?.pages?.[p]?.[i], { pages, restoreId: null });

export function pageRemovalBlock(pages, assignments, path, page) {
  const rows = parentAt(pages, path)?.pages;
  if (!Number.isInteger(page) || !Array.isArray(rows?.[page]) || rows.length < 2) return "home.lastPage";
  // A legacy fixed assignment would cover the new first home page.
  if (rows[page].some((_, i) => reservedSlot(assignments, path, page, i))) return "home.fixedPage";
  return null;
}

export function pageRemovalScope(row) {
  if (row.every(key => key === "")) return null;
  const { folders, buttons } = deletionScope({ pages: [row] });
  return { folders, buttons };
}

const shift = (item, page) => item.page > page ? { ...item, page: item.page - 1 } : item;

// Only layout coordinates move. Feature shortcuts (page:N) and shared inputs do not.
export function removePage({ pages, assignments = {}, trash = [], quickPages }, path, page) {
  if (pageRemovalBlock(pages, assignments, path, page)) return null;
  const next = structuredClone(pages);
  const parent = parentAt(next, path);
  parent.pages.splice(page, 1);
  const change = { pages: next };
  if (!path.length && quickPages) {
    change.quickPages = quickPages.filter(item => item.page !== page).map(item => shift(item, page));
  }
  // The next page can occupy exactly the same coordinates as a deleted page.
  // Remember that the original no longer exists, even if a new page is added later.
  const affected = item => item.parentId === parent.restoreId && !item.pageRemoved && item.page >= page;
  if (parent.restoreId !== undefined && trash.some(affected)) {
    change.trash = trash.map(item => {
      if (!affected(item)) return item;
      return item.page === page ? { ...item, pageRemoved: true } : shift(item, page);
    });
  }
  return { change, page: Math.min(page, parent.pages.length - 1) };
}
