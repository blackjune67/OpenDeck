import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import assert from "node:assert/strict";
import test from "node:test";
import { choices, choose, isSelect } from "./select.mjs";
import { blankPage, newFolder } from "../src/domain/quickSetup.js";

// This fixture predates empty new folders: it keeps an Up key in slot 10 of each folder.
const withUp = name => { const f = newFolder(name); f.pages[0][9] = "up"; return f; };

test("editor supports destination copies, Up and breadcrumb drops and cross-page drag swaps", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const folder = withUp("Work");
  folder.pages[0][0] = "summary";
  folder.pages[0][1] = withUp("Child");
  folder.pages[0][4] = "limits";
  folder.pages.push(blankPage().fill("machines"));
  const pages = [[folder, "", withUp("Other"), ...Array(7).fill("")]];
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
  const destinationField = () => ui.root.findByProps({ className: "transfer-destination" }).findAll(isSelect)[0];
  const destinations = () => [...new Set(ui.root.findAll(n => n.props?.className === "select-group" && typeof n.type === "string")
    .filter(g => g.props.id.startsWith(destinationField().props["aria-controls"])).map(g => g.children.join("")))];
  assert.ok(destinations().includes("Other"));
  assert.ok(destinations().every(label => !/Work|Child/.test(label)));
  assert.ok(buttons().every(button => !/into Other/.test(button.children.join(""))));
  act(() => control("folder-open").props.onClick());
  const limitsOptions = () => ui.root.findAll(n => n.props?.role === "option" && typeof n.type === "string" && n.props["data-value"] === "limits");
  assert.equal(limitsOptions().length, 0);
  assert.ok(ui.root.findAllByType("p").some(n => n.children.join("").includes("5-hour and weekly limits")));
  act(() => slot(4).props.onClick());
  assert.equal(limitsOptions().length, 1, "a saved Limits shortcut remains editable");
  act(() => slot(0).props.onClick());
  assert.ok(destinations().includes("Work / Child"));
  const other = choices(destinationField(), ui.root).find(o => o.label.includes("Other") && JSON.parse(o.value).page === 0);
  await choose(destinationField(), other.value, ui.root);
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

// A profile key over a home folder (a key assigned on the Keys tab while the deck showed that
// folder) must not make the folder look gone: the slot says what it hides and can still open it.
test("a profile key over a home folder says what it hides and the folder still opens", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const dev = newFolder("Dev");
  dev.pages[0][0] = { type: "app", name: "Ghostty", path: "/Applications/Ghostty.app" };
  const app = { type: "app", name: "Notes", path: "/System/Applications/Notes.app" };
  const pages = [[dev, app, "summary", "", ...Array(6).fill("")]];
  const assignments = { "btn:0": { type: "app", name: "Radio", path: "/Applications/Radio.app" }, "btn:1": "none", "btn:2": "volume_up", "btn:3": "none" };
  let draft, ui;
  act(() => {
    ui = create(h(QueryClientProvider, { client }, h(Editor, {
      pages, assignments, assignmentLabel: i => ({ 0: "Radio", 1: "None", 2: "Volume up", 3: "None" })[i],
      onChange: next => { draft = next; },
    })));
  });
  t.after(() => act(() => ui.unmount()));
  const text = n => (typeof n === "string" ? n : (n.children || []).map(text).join(""));
  const slots = () => ui.root.findAllByType("button").filter(b => b.props.onDragStart);
  const hidden = () => slots().map(b => b.findAll(n => n.props?.className === "home-key-hidden").map(text).join(""));
  assert.deepEqual(hidden().slice(0, 4), ["Dev", "Notes", "Summary", ""], "each covered slot names what is under it; an empty one names nothing");
  const inspector = () => text(ui.root.findByProps({ className: "home-inspector" }));
  assert.match(inspector(), /The ‘Dev’ folder is hidden under this key/);
  const open = ui.root.findAllByType("button").find(b => b.props.className?.split(" ").includes("folder-open"));
  assert.ok(open, "the covered folder can still be opened");
  act(() => open.props.onClick());
  assert.equal(text(slots()[0]).includes("Ghostty"), true, "the folder shows its saved apps");
  assert.equal(draft, undefined, "looking inside changes nothing");
  act(() => ui.root.findAllByType("button").find(b => b.props.className?.includes("transfer-up")).props.onClick());
  act(() => slots()[1].props.onClick());
  assert.match(inspector(), /The ‘Notes’ app is hidden under this key/);
  assert.ok(!ui.root.findAllByType("button").some(b => b.props.className?.split(" ").includes("folder-open")), "only folders get an open button");
});

// A folder's "Move or duplicate" starts closed, stays open while the same folder is edited,
// closes for another place, stays open with the error when a move fails and closes after one
// that succeeds, forgetting the destination.
test("a folder's move and duplicate controls fold away per place", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const full = { name: "Full", pages: [Array(10).fill("summary")] };
  let pages = [[newFolder("Work"), newFolder("Spare"), full, "machines", ...Array(6).fill("")]];
  let ui;
  const render = () => h(QueryClientProvider, { client }, h(Editor, {
    pages, assignments: {}, onChange: next => { pages = next; ui.update(render()); }, onTrash: next => { pages = next.pages; },
  }));
  act(() => { ui = create(render()); });
  t.after(() => act(() => ui.unmount()));
  const details = () => ui.root.findAllByType("details")[0];
  const slot = i => ui.root.findAllByType("button").filter(b => b.props.onDragStart)[i];
  const toggle = open => act(() => details().props.onToggle({ currentTarget: { open } }));
  const selector = () => details().findAll(isSelect)[0];
  const pick = label => {
    const option = choices(selector(), ui.root).find(o => o.label.startsWith(label) && JSON.parse(o.value).page === undefined);
    act(() => selector().props.onClick());
    act(() => ui.root.findAll(n => n.props?.role === "option" && n.props["data-value"] === option.value && typeof n.type === "string")[0].props.onClick());
  };

  const button = name => details().findAllByType("button").find(b => b.props.className.includes(name));

  assert.equal(ui.root.findAllByType("details").length, 1, "only the folder has one");
  assert.equal(details().props.open, false, "closed at first");
  assert.equal(text(details().findByType("summary")), "Move or duplicate");
  toggle(true);
  assert.equal(details().props.open, true);
  // Editing the same folder keeps it open.
  const color = ui.root.findAll(n => n.type === "input" && n.props.type === "color")[0];
  act(() => color.props.onChange({ target: { value: "#000000" } }));
  assert.equal(details().props.open, true);
  assert.equal(pages[0][0].color, "#000000");
  // Another folder starts closed, and the first one is closed again when it comes back.
  act(() => slot(1).props.onClick());
  assert.equal(details().props.open, false);
  act(() => slot(0).props.onClick());
  assert.equal(details().props.open, false);
  // A move that fails keeps it open and says why.
  toggle(true);
  pick("Full");
  act(() => button("transfer-move").props.onClick());
  assert.equal(details().props.open, true);
  assert.ok(ui.root.findAll(n => n.props.role === "alert").length > 0);
  assert.ok(pages[0][0].name === "Work", "nothing moved");
  // A duplicate that succeeds closes it and forgets the destination.
  pick("Spare");
  act(() => button("transfer-copy").props.onClick());
  assert.ok(pages[0][1].pages.flat().some(k => k?.name?.startsWith("Work")));
  assert.equal(details().props.open, false);
  toggle(true);
  assert.doesNotMatch(selector().props.value, /\[0,1\]/, "the old destination is gone");
  // Moving it to the trash closes it: a folder restored into this slot starts closed.
  toggle(true);
  const trashed = ui.root.findAll(n => n.type === "button" && n.props.className?.includes("btn-danger"))[0];
  act(() => trashed.props.onClick());
  pages = structuredClone(pages);
  pages[0][0] = newFolder("Back");
  act(() => ui.update(render()));
  assert.equal(details().props.open, false);
  // Non-folders keep the open controls.
  act(() => slot(3).props.onClick());
  assert.equal(ui.root.findAllByType("details").length, 0);
  assert.ok(ui.root.findAll(n => n.props.className === "transfer-destination").length === 1);
});

const text = node => (node.children || []).map(c => (typeof c === "string" ? c : text(c))).join("");
