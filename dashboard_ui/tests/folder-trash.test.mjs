import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import { deletionScope, restoreFolder, restorePlan, trashFolder } from "../src/domain/folderTrash.js";
import { newId } from "../src/shared/id/newId.js";

const row = (...keys) => [...keys, ...Array(10 - keys.length).fill("")];
const folder = name => ({ name, pages: [row("up")] });
const app = { type: "app", name: "work", path: "/Applications/Test.app", icon: "cached" };
const work = { name: "work", pages: [row("up", app, folder("web")), row(folder("api"), "machines")] };
const home = [row("summary"), row("", work)];

test("counts and restores the complete tree at the original slot before any earlier vacancy", () => {
  assert.deepEqual(deletionScope(work), { name: "work", folders: 2, buttons: 5 });
  const { pages, trash } = trashFolder(home, [], [], 1, 1, newId);
  assert.deepEqual(pages, [row("summary"), row()]);
  assert.deepEqual(restoreFolder(pages, trash, {}, trash[0], {}), { pages: home, trash: [] });
  assert.equal(home[1][1], work);
});

test("alternate home slot skips assignments and checks conflicts anywhere in the profile", () => {
  const { pages, trash } = trashFolder(home, [], [], 1, 1, newId);
  pages[1][1] = { name: "work", pages: [row(folder("web"))] };
  const assignments = { "btn:1": "page:3" };
  const args = [pages, trash, assignments, trash[0]];
  assert.deepEqual(restorePlan(pages, assignments, trash[0]).conflicts, ["work", "web"]);
  for (const names of [[], ["work", "new"], ["new", "new"], ["new", "api"]]) {
    assert.equal(restoreFolder(...args, names).error, "home.duplicate");
  }
  const restored = restoreFolder(...args, ["other", "client"]);
  assert.equal(restored.pages[0][2].name, "other");
  assert.equal(restored.pages[0][2].pages[0][2].name, "client");
  assert.deepEqual(restored.pages[1], pages[1]);
  assert.equal(restored.pages.length, 2);
  assert.deepEqual(trash[0].folder, work);
});

test("a renamed parent retains its child, with no fallback to home or a new page", () => {
  const { pages, trash } = trashFolder(home, [], [[1, 1]], 0, 2, newId);
  const parent = pages[1][1];
  parent.name = "renamed";
  const restore = () => restoreFolder(pages, trash, {}, trash[0], []);
  assert.deepEqual(restore().pages[1][1].pages[0][2], folder("web"));
  parent.pages[0].fill("summary");
  assert.deepEqual(restore().pages[1][1].pages[1][2], folder("web"));
  parent.pages[1].fill("summary");
  const before = structuredClone({ pages, trash });
  assert.equal(restore().error, "bin.full");
  assert.deepEqual({ pages, trash }, before);
  pages[1][1] = folder("renamed");
  assert.equal(restore().error, "bin.parentMissing");
  assert.equal(trash.length, 1);
  assert.equal(restoreFolder([row().fill("up")], [], {}, trashFolder(home, [], [], 1, 1, newId).trash[0], []).error, "bin.full");
});

test("dashboard previews deletion counts, keeps them in draft, and offers only valid restores", async () => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  try {
    const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
    const render = (pages, trash = []) => renderToStaticMarkup(h(QueryClientProvider,
      { client: new QueryClient() }, h(Editor, { pages, trash, assignments: {} })));
    const original = [row(work)];
    const { pages, trash } = trashFolder(original, [], [], 0, 0, newId);
    assert.match(render(original), /2 subfolders and 5 buttons/);
    assert.match(render(pages, trash), /2 subfolders and 5 buttons/);
    assert.match(render(pages, trash), /Original slot in .*page 1, key 1/);
    const conflict = render(original, trash);
    assert.match(conflict, /page 1, key 2/);
    assert.equal(conflict.match(/Enter a new name/g).length, 3);
    const full = render([row().fill("summary")], trash);
    assert.match(full, /Kept in trash/);
    assert.doesNotMatch(full, />Restore</);
  } finally {
    await vite.close();
  }
});
