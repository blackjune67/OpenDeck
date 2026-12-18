import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import { blockedFolder } from "../src/domain/navigation.js";

const blank = () => Array(10).fill("");
const disabled = { "btn:10": "none", "btn:11": "volume_down", "btn:12": "none", "btn:13": "none" };

test("new folders start empty, leave by the wide key's hold, and the picker offers all navigation actions", async () => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  try {
    const { default: Editor, newFolder } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
    const folder = newFolder("개발");
    const page = folder.pages[0];
    assert.deepEqual(page.filter(Boolean), [], "no Up key is added");
    const pages = [[folder]];
    const { "btn:13": _, ...wideFree } = disabled;
    assert.equal(blockedFolder(pages, wideFree, {}, false), null, "the unassigned wide key is the way out");
    assert.deepEqual(blockedFolder(pages, disabled, {}, false), { name: "개발", page: 1 });
    for (let i = 0; i < 10; i++) {
      page[i] = "up";
      assert.equal(blockedFolder(pages, disabled, {}, false), null);
      page[i] = "";
    }
    const html = renderToStaticMarkup(h(QueryClientProvider, { client: new QueryClient() },
      h(Editor, { pages: [blank()], assignments: {} })));
    for (const action of ["page_prev", "page_next", "up", "home"])
      assert.ok(html.includes(`role="option" data-value="${action}"`));
  } finally {
    await vite.close();
  }
});

test("draft checks page paths, hardware availability and nested traps before save", () => {
  const child = { name: "child", pages: [["up"], ["page_next"], ["page_prev"]] };
  const root = [[{ name: "parent", pages: [["home", child]] }]];
  const trap = { name: "child", page: 2 };
  assert.equal(blockedFolder(root, {}, {}, false), null);
  assert.deepEqual(blockedFolder(root, { ...disabled, "btn:0": "home" }, {}, false), trap);
  for (const slot of ["phys:0", "phys:1", "knob:0:press", "knob:1:press", "knob:2:press"]) {
    for (const action of ["home", "up"]) {
      assert.equal(blockedFolder(root, disabled, { [slot]: action }, true), null);
      assert.deepEqual(blockedFolder(root, disabled, { [slot]: action }, false), trap);
    }
  }
  assert.deepEqual(blockedFolder(root, disabled, { "knob:0:left": "up" }, true), trap);
  child.pages[2][0] = "page_next";
  assert.deepEqual(blockedFolder(root, disabled, {}, false), trap, "last page does not wrap");
  child.pages[2][0] = "up";
  assert.equal(blockedFolder(root, disabled, {}, false), null);
});

test("an unassigned wide key counts as Up: its long press leaves the folder on both models", () => {
  const app = { type: "app", name: "Example", path: "/Applications/Example.app" };
  const apps = { "btn:10": app, "btn:11": app, "btn:12": app };
  const root = [[{ name: "Dev", pages: [[...Array(8).fill(""), "page_next", "up"], blank()] }]];
  for (const extra of [false, true]) assert.equal(blockedFolder(root, apps, {}, extra), null);
  for (const v of ["none", "volume_up", app])
    assert.deepEqual(blockedFolder(root, { ...apps, "btn:13": v }, {}, false), { name: "Dev", page: 2 });
  assert.equal(blockedFolder(root, { ...apps, "btn:13": "up" }, {}, false), null);
});

test("inside a folder, a D200 (or unknown model) is told to hold the wide key; D200X and a covered wide key are not", async () => {
  Object.defineProperty(globalThis, "navigator", { value: { language: "en-US" }, configurable: true });
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  try {
    const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
    const { act, create } = await import("react-test-renderer");
    const folder = { name: "Dev", pages: [blank()] };
    const hint = async (extraInputs, assignments) => {
      let ui;
      await act(async () => {
        ui = create(h(QueryClientProvider, { client: new QueryClient() },
          h(Editor, { pages: [[folder, ...Array(9).fill("")]], assignments, extraInputs, onChange() {} })));
      });
      const has = () => ui.root.findAll((n) => n.props?.className === "home-wide-hint").length > 0;
      const atRoot = has();
      await act(async () => { ui.root.find((n) => n.props?.className === "btn btn-primary folder-open").props.onClick(); });
      const inside = has();
      ui.unmount();
      return [atRoot, inside];
    };
    assert.deepEqual(await hint(false, {}), [false, true], "D200 inside a folder");
    assert.deepEqual(await hint(undefined, {}), [false, true], "unknown model follows the D200 rule");
    assert.deepEqual(await hint(true, {}), [false, false], "D200X");
    assert.deepEqual(await hint(false, { "btn:13": "none" }), [false, false], "a covered wide key has no hold");
  } finally {
    await vite.close();
  }
});

test("a page with a go-home action (page:0, layout format 2) is an exit, like Home", () => {
  const page = blank();
  page[3] = "page:0";
  const pages = [[{ name: "Work", pages: [page] }, ...blank().slice(1)]];
  assert.equal(blockedFolder(pages, disabled, {}, false), null);
  page[3] = "page:4";
  assert.deepEqual(blockedFolder(pages, disabled, {}, false), { name: "Work", page: 1 });
});
