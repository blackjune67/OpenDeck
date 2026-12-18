// The deck screen preview names each key from the screen's own key text (the drawn keys,
// covers included): the picture's alt, the pickable key's label and the text fallback agree.
import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { createServer } from "vite";

globalThis.sessionStorage = { store: {}, getItem(k) { return this.store[k] ?? null; }, setItem(k, v) { this.store[k] = v; } };
globalThis.window ??= { addEventListener() {}, removeEventListener() {} };

const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));

test("a covered key is named by what is drawn on it, in alt, aria-label and the text fallback", async (t) => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  t.after(() => vite.close());
  const { default: ScreenPreview } = await vite.ssrLoadModule("/src/shared/deck/ScreenPreview.jsx");
  const keys = Array.from({ length: 14 }, (_, i) => ({ slot: `btn:${i}`, header: "", title: `Key ${i}`, sub: "", icon: true, rev: 1 }));
  // Key 11 shows the action assigned over it; key 12 has no picture.
  keys[10] = { ...keys[10], header: "", title: "Volume up" };
  keys[11] = { ...keys[11], title: "Home", icon: false };
  const screen = { page: 0, rev: 1, keys };
  let ui;
  await act(async () => { ui = create(h(ScreenPreview, { screen, selected: "btn:10", onSelect() {} })); });
  t.after(() => act(() => ui.unmount()));
  const buttons = ui.root.findAll((n) => n.type === "button");
  const key11 = buttons[10];
  assert.equal(key11.findByType("img").props.alt, "Volume up");
  assert.match(key11.props["aria-label"], /Volume up$/);
  const key12 = buttons[11];
  assert.equal(key12.findAll((n) => n.type === "img").length, 0);
  assert.equal(text(key12.findByProps({ className: "preview-key-name" })), "Home");
  assert.match(key12.props["aria-label"], /Home$/);
});
