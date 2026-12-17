import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import assert from "node:assert/strict";
import test from "node:test";
import { blankPage, newFolder } from "../src/domain/quickSetup.js";

test("editor supports destination copies, Up and breadcrumb drops and cross-page drag swaps", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const folder = newFolder("Work");
  folder.pages[0][0] = "summary";
  folder.pages[0][1] = newFolder("Child");
  folder.pages[0][4] = "limits";
  folder.pages.push(blankPage().fill("machines"));
  const pages = [[folder, "", newFolder("Other"), ...Array(7).fill("")]];
  let draft, ui;
  act(() => {
    ui = create(h(QueryClientProvider, { client }, h(Editor, {
      pages, assignments: { "btn:1": "limits" }, onChange: next => { draft = next; },
    })));
  });
  t.after(() => act(() => ui.unmount()));
  const buttons = () => ui.root.findAllByType("button");
  const slot = i => buttons().filter(b => b.props.onDragStart)[i];
  const control = name => buttons().find(b => b.props.className?.split(" ").includes(name));
  const destinations = () => ui.root.findAllByType("optgroup").map(group => group.props.label);
  assert.ok(destinations().includes("Other"));
  assert.ok(destinations().every(label => !/Work|Child/.test(label)));
  assert.ok(buttons().every(button => !/into Other/.test(button.children.join(""))));
  act(() => control("folder-open").props.onClick());
  const limitsOptions = () => ui.root.findAllByType("option").filter(o => o.props.value === "limits");
  assert.equal(limitsOptions().length, 0);
  assert.ok(ui.root.findAllByType("p").some(n => n.children.join("").includes("5-hour and weekly limits")));
  act(() => slot(4).props.onClick());
  assert.equal(limitsOptions().length, 1, "a saved Limits shortcut remains editable");
  act(() => slot(0).props.onClick());
  assert.ok(destinations().includes("Work / Child"));
  const selector = ui.root.findByProps({ className: "transfer-destination" }).findByType("select");
  const other = selector.findAllByType("option").find(o => o.children.join("").includes("Other") &&
    JSON.parse(o.props.value).page === 0);
  act(() => selector.props.onChange({ target: { value: other.props.value } }));
  act(() => control("transfer-copy").props.onClick());
  assert.equal(draft[0][2].pages[0][0], "summary");
  assert.equal(draft[0][0].pages[0][0], "summary");

  const event = { preventDefault() {}, dataTransfer: { setData() {} } };
  const start = () => act(() => slot(0).props.onDragStart(event));
  for (const target of [slot(9), control("transfer-crumb"), control("transfer-up")]) {
    draft = null;
    start();
    act(() => target.props.onDrop(event));
    assert.equal(draft[0][3], "summary");
    assert.equal(draft[0][0].pages[0][0], "");
  }
  start();
  act(() => slot(9).props.onDrop({ ...event, shiftKey: true }));
  assert.equal(draft[0][0].pages[0][0], "up");
  start();
  act(() => buttons().filter(b => b.props.onDragEnter)[1].props.onDragEnter());
  act(() => slot(2).props.onDrop(event));
  assert.equal(draft[0][0].pages[0][0], "machines");
  assert.equal(draft[0][0].pages[1][2], "summary");
});
