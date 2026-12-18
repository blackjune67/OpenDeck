import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";
import assert from "node:assert/strict";
import test from "node:test";

test("media keys on a home slot show the deck's media symbol; other actions keep theirs", async t => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: Editor } = await vite.ssrLoadModule("/src/features/profiles/home-editor/FolderEditor.jsx");
  const { Icon } = await vite.ssrLoadModule("/src/shared/ui/Icon.jsx");
  const client = new QueryClient({ defaultOptions: { queries: { enabled: false } } });
  const row = ["media_previous", "media_play_pause", "media_next", "media_mute", "volume_up", "up", "", "", "", ""];
  let ui;
  act(() => {
    ui = create(h(QueryClientProvider, { client }, h(Editor, {
      pages: [row], assignments: {}, onChange() {}, actionLabel: id => (id.startsWith("media") || id === "volume_up" ? id : null),
    })));
  });
  t.after(() => act(() => ui.unmount()));
  const faces = ui.root.findAll(n => n.props.className === "home-key-face");
  const icon = i => faces[i].findAllByType(Icon)[0]?.props.name;
  assert.deepEqual([0, 1, 2, 3].map(icon), ["mediaPrevious", "mediaPlayPause", "mediaNext", "mediaMute"]);
  assert.equal(icon(4), "zap", "other device actions are unchanged");
  assert.equal(icon(5), "arrowUp");
});
