import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

test("app keys show retained icons, missing status, re-pick and fallback-only upload", async () => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  try {
    const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
    const client = new QueryClient();
    const key = { type: "app", path: "/Applications/Test.app", name: "Test", icon: "cached", fallback: false };
    const render = item => renderToStaticMarkup(h(QueryClientProvider, { client },
      h(Editor, { pages: [[item, ...Array(9).fill("")]], assignments: {} })));
    assert.match(render(""), /Pick installed app/);
    // The installed-app button comes before the tap it fills, also with press actions.
    const first = (html) => html.indexOf("Short press") > 0 && html.indexOf("Pick installed app") < html.indexOf("Short press");
    const withPress = renderToStaticMarkup(h(QueryClientProvider, { client },
      h(Editor, { pages: [["", ...Array(9).fill("")]], assignments: {}, holdPicker: () => h("p", null, "Hold section") })));
    assert.ok(first(withPress), "app button, then tap");
    assert.ok(withPress.indexOf("Short press") < withPress.indexOf("Hold section"), "tap, then hold");
    assert.doesNotMatch(render(key), /type="file"|App not found/);
    client.setQueryData(["missingApps", [key.path]], [key.path]);
    const missing = render(key);
    assert.match(missing, /App not found/);
    assert.match(missing, /data:image\/png;base64,cached/);
    assert.match(missing, /Re-pick app/);
    assert.doesNotMatch(missing, /type="file"/);
    assert.match(render({ ...key, fallback: true, icon: "" }), /type="file"/);
  } finally {
    await vite.close();
  }
});

// A 404 from /api/apps/pick means the app is gone: say so, not "could not load".
test("picking an app that the server cannot find shows the missing message; other failures the generic one", async (t) => {
  const { act, create } = await import("react-test-renderer");
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: AppPicker } = await vite.ssrLoadModule("/src/features/profiles/app-picker/AppPicker.jsx");
  globalThis.document ??= { addEventListener() {}, removeEventListener() {}, getElementById() { return null; } };
  for (const [status, text] of [[404, "App not found"], [500, "Could not load app or image"]]) {
    globalThis.fetch = async (url) => url === "api/apps"
      ? { ok: true, status: 200, json: async () => [{ path: "/Applications/Gone.app", group: "mine" }] }
      : { ok: false, status, json: async () => null };
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    let ui;
    await act(async () => { ui = create(h(QueryClientProvider, { client }, h(AppPicker, { app: null, pages: {}, onPick() {} }))); });
    await act(async () => { ui.root.findByProps({ "aria-haspopup": "listbox" }).props.onClick(); await new Promise((r) => setTimeout(r, 10)); });
    await act(async () => { ui.root.findByProps({ role: "option" }).props.onClick(); await new Promise((r) => setTimeout(r, 10)); });
    const alert = ui.root.findByProps({ role: "alert" });
    assert.equal(alert.children.join(""), text);
    await act(async () => ui.unmount());
  }
});

const CATALOG = [
  { path: "/Applications/Slack.app", group: "mine" },
  { path: "/Applications/Notion.app", group: "mine" },
  { path: "/Users/sam/Applications/Notes Helper.app", group: "mine" },
  { path: "/System/Applications/Notes.app", group: "system" },
  { path: "/Applications/Safari.app", group: "system" },
];

test("the picker lists my apps or system apps; a search spans both under their headings", async (t) => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { appSections } = await vite.ssrLoadModule("/src/features/profiles/app-picker/AppPicker.jsx");
  assert.deepEqual(appSections(CATALOG, "mine", ""), [{ group: "mine", apps: ["/Users/sam/Applications/Notes Helper.app", "/Applications/Notion.app", "/Applications/Slack.app"] }]);
  assert.deepEqual(appSections(CATALOG, "system", " "), [{ group: "system", apps: ["/System/Applications/Notes.app", "/Applications/Safari.app"] }]);
  assert.deepEqual(appSections(CATALOG, "system", "NOTE"), [
    { group: "mine", apps: ["/Users/sam/Applications/Notes Helper.app"] },
    { group: "system", apps: ["/System/Applications/Notes.app"] },
  ]);
  assert.deepEqual(appSections(CATALOG, "mine", "zzz"), []);
});

test("the open picker starts on My apps with counts, switches tabs, and searches every list", async (t) => {
  const { act, create } = await import("react-test-renderer");
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: AppPicker } = await vite.ssrLoadModule("/src/features/profiles/app-picker/AppPicker.jsx");
  globalThis.document ??= { addEventListener() {}, removeEventListener() {}, getElementById() { return null; } };
  globalThis.fetch = async () => ({ ok: true, status: 200, json: async () => CATALOG });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  let ui;
  await act(async () => { ui = create(h(QueryClientProvider, { client }, h(AppPicker, { app: null, pages: {}, onPick() {} }))); });
  await act(async () => { ui.root.findByProps({ "aria-haspopup": "listbox" }).props.onClick(); await new Promise((r) => setTimeout(r, 10)); });
  const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));
  const tabs = () => ui.root.findAllByProps({ role: "tab" }).filter((n) => typeof n.type === "string");
  const options = () => ui.root.findAllByProps({ role: "option" }).filter((n) => typeof n.type === "string").map((n) => n.props.title);
  const headings = () => ui.root.findAll((n) => n.props?.className === "app-menu-heading").map(text);
  assert.deepEqual(tabs().map(text), ["My apps3", "System apps2"]);
  assert.deepEqual(tabs().map((n) => n.props["aria-selected"]), [true, false]);
  assert.equal(options().length, 3);
  assert.deepEqual(headings(), []);
  await act(async () => { tabs()[1].props.onClick(); });
  assert.deepEqual(options(), ["/System/Applications/Notes.app", "/Applications/Safari.app"]);
  const input = ui.root.findByProps({ role: "combobox" });
  await act(async () => { input.props.onChange({ target: { value: "notes" } }); });
  assert.deepEqual(headings(), ["My apps", "System apps"]);
  assert.deepEqual(options(), ["/Users/sam/Applications/Notes Helper.app", "/System/Applications/Notes.app"]);
  assert.deepEqual(tabs().map((n) => n.props["aria-selected"]), [false, false], "a search is not one tab");
  await act(async () => ui.unmount());
});
