import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import { blockedFolder } from "../src/domain/navigation.js";

const blank = () => Array(10).fill("");
const disabled = { "btn:10": "none", "btn:11": "volume_down", "btn:12": "none" };

test("new folders have one movable Up and the screen picker offers all navigation actions", async () => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  try {
    const { default: Editor, newFolder } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
    const folder = newFolder("개발");
    const page = folder.pages[0];
    assert.deepEqual(page.filter(Boolean), ["up"]);
    const pages = [[folder]];
    page[page.indexOf("up")] = "";
    assert.deepEqual(blockedFolder(pages, disabled, {}, false), { name: "개발", page: 1 });
    for (let i = 0; i < 10; i++) {
      page[i] = "up";
      assert.equal(blockedFolder(pages, disabled, {}, false), null);
      page[i] = "";
    }
    const html = renderToStaticMarkup(h(QueryClientProvider, { client: new QueryClient() },
      h(Editor, { pages: [blank()], assignments: {} })));
    for (const action of ["page_prev", "page_next", "up", "home"])
      assert.ok(html.includes(`<option value="${action}">`));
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
  assert.equal(blockedFolder(root, disabled, {}, false), null);
});
