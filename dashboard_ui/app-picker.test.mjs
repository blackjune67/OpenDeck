import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

test("app keys show retained icons, missing status, re-pick and fallback-only upload", async () => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom" });
  try {
    const { default: Editor } = await vite.ssrLoadModule("/src/FolderEditor.jsx");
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
