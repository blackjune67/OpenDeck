import assert from "node:assert/strict";
import test from "node:test";

const text = n => (typeof n === "string" ? n : (n.children || []).map(text).join(""));
import { EMPTY_FOLDER, addSetup, blankPage, createdSlot, featureSetups, newFolder, planSetup, presets, uniqueName } from "../src/domain/quickSetup.js";
import { createElement as h, useState } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

const app = { type: "app", name: "Chosen", path: "/Applications/Chosen.app", icon: "picked" };
const expected = {
  개발: [app],
  미디어: ["media_previous", "media_play_pause", "media_next", "media_mute", app],
};

test("quick setup adds only the named folder and its exact editable defaults", () => {
  assert.deepEqual(Object.keys(presets), Object.keys(expected));
  const home = [blankPage()];
  home[0][0] = "limits";
  const assigned = { "btn:1": "page:3" };
  for (const [name, keys] of Object.entries(expected)) {
    assert.equal(addSetup(home, assigned, name), home, "every folder preset needs an app");
    const next = addSetup(home, assigned, name, app);
    const folder = newFolder(name);
    folder.pages[0].splice(0, keys.length, ...keys);
    assert.deepEqual(next, [["limits", "", folder, ...Array(7).fill("")]]);
    assert.ok(!next[0][2].pages[0].includes("up"), "no Up key is added");
    assert.deepEqual(home, [["limits", ...Array(9).fill("")]]);
  }
  assert.equal(addSetup(home, assigned, "미디어"), home);
  assert.deepEqual(addSetup(home, assigned, "개발", app)[0][2].pages[0], [app, ...Array(9).fill("")], "개발 holds only the picked app");
  const other = { ...app, path: "/Applications/Other.app" };
  assert.deepEqual(addSetup(home, assigned, "미디어", other)[0][2].pages[0][4], other);
});

test("existing folders on any page open by path without edits, scoped to one profile", () => {
  for (const name of Object.keys(expected)) {
    for (const path of [[[0, 1]], [[1, 8]], [[1, 3], [2, 9]]]) {
      const pages = [blankPage(), blankPage()];
      let branch = pages;
      for (const [p, i] of path) {
        const folder = newFolder(branch === pages && path.length > 1 ? "도구" : name);
        folder.pages.push(blankPage(), blankPage());
        branch[p][i] = folder;
        branch = folder.pages;
      }
      branch[0][0] = "limits";
      const before = structuredClone(pages);
      assert.deepEqual(planSetup(pages, {}, name), { existing: path });
      assert.equal(addSetup(pages, {}, name, app), pages);
      assert.deepEqual(pages, before);
      assert.equal(addSetup([blankPage()], {}, name, app)[0][0].name, name);
    }
  }
});

test("preview and insertion use later vacancies before creating a new home page", () => {
  const pages = [blankPage().fill("limits"), blankPage().fill("summary")];
  pages[1][7] = "";
  assert.deepEqual(planSetup(pages, {}, "개발"), { page: 1, slot: 7 });
  const full = addSetup(pages, {}, "개발", app);
  assert.equal(full[1][7].name, "개발");
  assert.deepEqual(planSetup(full, {}, "stocks"), { page: 2, slot: 0 });
  const next = addSetup(full, {}, "stocks");
  assert.deepEqual(next.slice(0, 2), full);
  assert.deepEqual(next[2], ["stocks", ...Array(9).fill("")]);
});

test("dashboard previews each placement, retains full-home notices and opens duplicates without edits", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const { default: Picker } = await vite.ssrLoadModule("/src/features/profiles/app-picker/AppPicker.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const assignments = { "btn:0": "page:3" };
  let ui;
  t.after(() => act(() => ui.unmount()));
  const button = label => ui.root.findAllByType("button").find(b => (b.props["aria-label"] ?? text(b)) === label);
  const click = label => act(() => button(label).props.onClick());
  const statuses = () => ui.root.findAllByProps({ role: "status" }).map(text);

  for (const [name, defaults] of Object.entries(expected)) {
    for (const full of [false, true]) {
      const home = [blankPage().fill("summary"), blankPage().fill("limits")];
      home[0][0] = ""; // Reserved by an existing assignment.
      if (!full) home[1][6] = "";
      const before = structuredClone(home);
      const changes = [];
      const render = (pages, quickPages = []) => act(() => {
        const tree = h(QueryClientProvider, { client }, h(Editor, {
          key: name + full, pages, assignments, quickPages,
          onChange: (...args) => changes.push(args),
        }));
        if (ui) ui.update(tree);
        else ui = create(tree);
      });
      render(home);
      click(name);
      const notice = full ? `Home is full. Saving will create Home page 3 for ${name} in slot 1.`
                          : `Add ${name} to Home page 2, slot 7.`;
      assert.ok(statuses().includes(notice));
      assert.equal(changes.length, 0);
      {
        assert.equal(button("Add " + name).props.disabled, true);
        act(() => ui.root.findAllByType(Picker)[0].props.onPick(app));
      }
      click("Add " + name);
      assert.equal(changes.length, 1);
      const [[pages, created]] = changes;
      const wanted = structuredClone(before);
      if (full) wanted.push(blankPage());
      wanted.at(-1)[full ? 0 : 6] = { name, pages: [[...defaults, ...Array(10 - defaults.length).fill("")]] };
      assert.deepEqual(pages, wanted);
      assert.deepEqual(home, before);
      render(pages, created ? [created] : []);
      if (full) assert.ok(statuses().includes(notice));
      render(pages);
      assert.ok(!statuses().includes(notice));
    }

    const parent = newFolder("Custom");
    const existing = newFolder(name);
    existing.pages[0][0] = "limits";
    parent.pages.push([...Array(9).fill(""), existing]);
    const pages = [blankPage(), [...Array(9).fill(""), parent]];
    const before = structuredClone(pages);
    act(() => ui.update(h(QueryClientProvider, { client }, h(Editor, {
      key: name, pages, assignments, onChange: () => assert.fail("unexpected draft change"),
    }))));
    click(name);
    assert.match(statuses().join(""), /already exists/);
    assert.equal(button("Add " + name), undefined);
    click("Open existing folder");
    const crumbs = ui.root.findAllByType("span").filter(s => s.children[0] === " / ");
    assert.deepEqual(crumbs.map(s => s.children[1]), ["Custom", name]);
    assert.deepEqual(pages, before);
  }
});

test("summary, stocks and machines go straight into an empty home slot as one key, not a folder", () => {
  assert.deepEqual(featureSetups, ["summary", "stocks", "machines"]);
  const home = [["limits", "", ...Array(8).fill("")]];
  for (const id of featureSetups) {
    assert.deepEqual(planSetup(home, { "btn:1": "home" }, id), { page: 0, slot: 2 }, "skips the slot a profile key covers");
    assert.deepEqual(addSetup(home, { "btn:1": "home" }, id)[0].slice(0, 3), ["limits", "", id]);
    const there = [["", "", "", id, ...Array(6).fill("")], blankPage()];
    assert.deepEqual(planSetup(there, {}, id), { existing: [], at: [0, 3] });
    assert.equal(addSetup(there, {}, id), there, "already on home: nothing added");
    const inFolder = newFolder("개발");
    inFolder.pages[0][0] = id;
    assert.deepEqual(planSetup([[inFolder, ...Array(9).fill("")]], {}, id), { page: 0, slot: 1 }, "a copy inside a folder is not on home");
  }
  assert.ok(!("모니터링" in presets), "Machines replaces the old 모니터링 folder preset");
});

test("the chips come in two groups and a feature key is placed, or its home page opened", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const changes = [];
  let ui;
  const render = pages => act(() => {
    const tree = h(QueryClientProvider, { client }, h(Editor, { pages, assignments: {}, onChange: (...a) => changes.push(a) }));
    if (ui) ui.update(tree); else ui = create(tree);
  });
  t.after(() => act(() => ui.unmount()));
  const home = [blankPage().fill("limits"), blankPage().fill("limits")];
  home[1][6] = "";
  render(home);
  const groups = ui.root.findAll(n => n.props.className === "quick-group");
  assert.deepEqual(groups.map(g => g.findAllByType("button").map(b => b.children.join(""))),
    [["Summary", "Stocks", "Machines"], ["개발", "미디어", "New folder"]]);
  const button = label => ui.root.findAllByType("button").find(b => (b.props["aria-label"] ?? text(b)) === label);
  const statuses = () => ui.root.findAllByProps({ role: "status" }).map(text);
  act(() => button("Stocks").props.onClick());
  assert.ok(statuses().includes("Add the Stocks key to Home page 2, slot 7."));
  assert.equal(ui.root.findAll(n => n.props.className === "setup-preview").length, 0, "no folder contents preview");
  act(() => button("Add Stocks").props.onClick());
  const [[pages]] = changes;
  assert.equal(pages[1][6], "stocks");
  render(pages);
  act(() => button("Stocks").props.onClick());
  assert.ok(statuses().includes("The Stocks key is already on Home page 2, slot 7."));
  assert.equal(button("Add Stocks"), undefined);
  act(() => button("Open that page").props.onClick());
  assert.equal(ui.root.findAll(n => n.props["aria-current"] === "page")[0].children.join(""), "2");
});

test("an empty folder gets a name no folder uses, needs no app, and the new item is selected", async t => {
  const nested = newFolder("New folder");
  const home = [[{ name: "Tools", pages: [[nested, ...Array(9).fill("")]] }, ...Array(9).fill("")]];
  assert.equal(uniqueName(home, "New folder"), "New folder 1", "nested names count");
  assert.equal(uniqueName([blankPage()], "New folder"), "New folder");
  // The smallest free number: 1 is taken, 2 is free though 3 is taken.
  const numbered = [[newFolder("New folder"), newFolder("New folder 1"), newFolder("New folder 3"), ...Array(7).fill("")]];
  assert.equal(uniqueName(numbered, "New folder"), "New folder 2");
  const added = addSetup(home, {}, EMPTY_FOLDER, null, "New folder 1");
  assert.deepEqual(added[0][1], { name: "New folder 1", pages: [blankPage()] });
  // A name a folder already uses, or no name, adds nothing.
  assert.equal(addSetup(home, {}, EMPTY_FOLDER, null, "New folder"), home);
  assert.equal(addSetup(home, {}, EMPTY_FOLDER, null, ""), home);
  assert.equal(createdSlot(EMPTY_FOLDER), 0);
  assert.equal(createdSlot("개발", app), 1);
  assert.equal(createdSlot("미디어", app), 5);
  assert.equal(createdSlot("stocks"), 0);

  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const { default: Picker } = await vite.ssrLoadModule("/src/features/profiles/app-picker/AppPicker.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  let ui;
  const start = [blankPage(), blankPage()];
  start[0].fill("limits");
  start[0][3] = "";
  let pages = start;
  // The draft and the place change in one render, as on the profile screen.
  function Host() {
    const [current, setCurrent] = useState(start);
    pages = current;
    return h(Editor, { pages: current, assignments: {}, onChange: setCurrent });
  }
  const render = () => act(() => {
    if (!ui) ui = create(h(QueryClientProvider, { client }, h(Host)));
  });
  t.after(() => act(() => ui.unmount()));
  const button = label => ui.root.findAllByType("button").find(b => (b.props["aria-label"] ?? text(b)) === label);
  const statuses = () => ui.root.findAllByProps({ role: "status" }).map(text);
  const title = () => ui.root.findAll(n => n.props.className === "inspector-title")[0].children.join("");
  const crumbs = () => ui.root.findAllByType("span").filter(s => s.children[0] === " / ").map(s => s.children[1]);
  render();

  // A feature key: placed, and selected on its page.
  act(() => button("Stocks").props.onClick());
  act(() => button("Add Stocks").props.onClick());
  render();
  assert.equal(pages[0][3], "stocks");
  assert.equal(title(), "Slot 4");
  // Opening it again selects it where it is.
  act(() => button("Stocks").props.onClick());
  act(() => button("Open that page").props.onClick());
  assert.equal(title(), "Slot 4");

  // An empty folder: no app needed; it opens with its first slot selected.
  act(() => button("New folder").props.onClick());
  assert.ok(statuses().includes("Will be added to Home page 2, slot 1."));
  assert.ok(ui.root.findAll(n => n.type === "input" && n.props.placeholder === "New folder")[0], "the default name is in the field");
  assert.equal(ui.root.findAllByType(Picker).length, 0, "no app picker");
  assert.equal(button("Add New folder").props.disabled, false);
  act(() => button("Add New folder").props.onClick());
  render();
  assert.deepEqual(pages[1][0], { name: "New folder", pages: [blankPage()] });
  assert.deepEqual(crumbs(), ["New folder"]);
  assert.equal(title(), "Slot 1");

  // 미디어: the four media keys and the app, then its first empty slot is selected.
  act(() => button("미디어").props.onClick());
  act(() => ui.root.findAllByType(Picker)[0].props.onPick(app));
  act(() => button("Add 미디어").props.onClick());
  render();
  assert.deepEqual(crumbs(), ["미디어"]);
  assert.equal(title(), "Slot 6");
  // A second empty folder gets its own name.
  act(() => button("New folder").props.onClick());
  assert.ok(statuses().includes("Will be added to Home page 2, slot 3."));
  const field = () => ui.root.findAll(n => n.type === "input" && n.props.placeholder === "New folder 1")[0];
  assert.ok(field(), "the name field shows the default name");
  const alerts = () => ui.root.findAllByProps({ role: "alert" }).filter(n => n.type === "p");
  // A typed name is used as it is; the note keeps saying only where it goes.
  act(() => field().props.onChange({ target: { value: "  Work  " } }));
  assert.ok(statuses().includes("Will be added to Home page 2, slot 3."));
  assert.equal(field().props["aria-describedby"], ui.root.findAllByProps({ role: "status" }).at(-1).props.id);
  // A name a folder already uses is refused, as renaming refuses it.
  act(() => field().props.onChange({ target: { value: "미디어" } }));
  assert.equal(alerts().length, 1);
  assert.equal(field().props["aria-invalid"], true);
  assert.equal(field().props["aria-describedby"], alerts()[0].props.id, "the error is where the note was");
  assert.equal(button("Add New folder").props.disabled, true);
  act(() => field().props.onChange({ target: { value: "Work" } }));
  assert.equal(alerts().length, 0);
  act(() => button("Add New folder").props.onClick());
  render();
  assert.deepEqual(pages[1][2], { name: "Work", pages: [blankPage()] });
  assert.deepEqual(crumbs(), ["Work"]);
  // Opening the chip again starts with an empty field.
  act(() => button("New folder").props.onClick());
  assert.equal(field().props.value, "");
});
