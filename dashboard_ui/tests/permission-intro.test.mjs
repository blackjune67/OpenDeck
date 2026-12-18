import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

let vite, PermissionIntro, takeFirstLaunch;
test.before(async () => {
  vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  ({ PermissionIntro, takeFirstLaunch } = await vite.ssrLoadModule("/src/features/settings/PermissionIntro.jsx"));
});
test.after(() => vite.close());

test("only the native launch consumes the hint and a reload does not replay it", () => {
  const location = new URL("http://127.0.0.1:8765/?firstLaunch=1&keep=yes#/settings");
  const view = { location, history: { replaceState: (_, __, url) => { location.href = url.href; } } };
  assert.equal(takeFirstLaunch(view), false);
  view.webkit = { messageHandlers: {} };
  assert.equal(takeFirstLaunch(view), true);
  assert.equal(location.href, "http://127.0.0.1:8765/?keep=yes#/settings");
  assert.equal(takeFirstLaunch(view), false);
});

async function render(t, initial = {}) {
  const client = new QueryClient();
  const calls = [];
  const answers = [initial];
  const fetch = globalThis.fetch;
  globalThis.fetch = async (url, { method, body }) => {
    assert.equal(url, "api/control-permission");
    calls.push(method === "GET" ? "check" : JSON.parse(body).action);
    const { ok = true, granted = false, packaged = true } = answers.shift() ?? {};
    return { ok, json: async () => ({ granted, packaged, pane: "override" }) };
  };
  let ui;
  let shown = 0;
  const settle = () => act(async () => { await new Promise(r => setTimeout(r, 20)); });
  await act(async () => {
    ui = create(h(QueryClientProvider, { client }, h(PermissionIntro)), {
      createNodeMock: () => ({ showModal() { shown++; this.open = true; } }),
    });
  });
  t.after(() => {
    act(() => ui.unmount());
    globalThis.fetch = fetch;
    client.clear();
  });
  await settle();
  return {
    calls, answers, shown: () => shown, dialog: () => ui.root.findAllByType("dialog")[0],
    async click(label) {
      const button = ui.root.findAllByType("button").find(n => n.children.join("") === label);
      assert.ok(button, label);
      await act(async () => { await button.props.onClick(); });
      await settle();
    },
  };
}

for (const [name, status] of [["already granted", { granted: true }], ["CLI", { packaged: false }], ["unavailable", { ok: false }]]) {
  test("no first-launch prompt when " + name, async (t) => {
    const s = await render(t, status);
    assert.equal(s.shown(), 0);
    assert.equal(s.dialog(), undefined);
    assert.deepEqual(s.calls, ["check"]);
  });
}

test("Not now dismisses the guide without requesting permission or opening settings", async (t) => {
  const s = await render(t);
  assert.equal(s.shown(), 1);
  await s.click("Not now");
  assert.equal(s.dialog(), undefined);
  assert.deepEqual(s.calls, ["check"]);
});

test("a pending request opens Settings automatically once and users can reopen it", async (t) => {
  const s = await render(t);
  s.answers.push({ ok: false }, { granted: false }, { granted: false }, { granted: true });
  await s.click("Request access");
  assert.ok(s.dialog().findByProps({ role: "alert" }));
  await s.click("Request access");
  assert.deepEqual(s.calls, ["check", "request", "request", "settings"]);
  assert.match(s.dialog().findByProps({ role: "status" }).children.join(""), /System & App Protection Override/);
  await s.click("Open System Settings");
  await s.click("Done");
  assert.equal(s.dialog(), undefined);
  assert.deepEqual(s.calls, ["check", "request", "request", "settings", "settings"]);
  assert.equal(s.shown(), 1);
});

test("immediate approval never opens System Settings", async (t) => {
  const s = await render(t);
  s.answers.push({ granted: true });
  await s.click("Request access");
  await s.click("Done");
  assert.deepEqual(s.calls, ["check", "request"]);
});

test("if opening Settings fails, retry the shortcut without repeating the permission request", async (t) => {
  const s = await render(t);
  s.answers.push({ granted: false }, { ok: false });
  await s.click("Request access");
  assert.ok(s.dialog().findByProps({ role: "alert" }));
  await s.click("Open System Settings");
  await s.click("Not now");
  assert.deepEqual(s.calls, ["check", "request", "settings", "settings"]);
});
