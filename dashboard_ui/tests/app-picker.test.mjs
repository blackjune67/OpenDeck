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
      ? { ok: true, status: 200, json: async () => ["/Applications/Gone.app"] }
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
