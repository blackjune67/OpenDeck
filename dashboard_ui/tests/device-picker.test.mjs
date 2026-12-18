import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createServer } from "vite";

test("the device picker only saves explicit D200 or D200X choices", async (t) => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  const { DevicePicker } = await vite.ssrLoadModule("/src/shared/deck/DevicePicker.jsx");
  const client = new QueryClient();
  const calls = [], reads = [];
  const original = globalThis.fetch;
  let ui;
  t.after(async () => {
    act(() => ui?.unmount());
    globalThis.fetch = original;
    await vite.close();
  });
  client.invalidateQueries = ({ queryKey }) => reads.push(queryKey[0]);
  globalThis.fetch = async (url, init) => {
    calls.push([url, init.method, JSON.parse(init.body)]);
    return { ok: true, status: 200, json: async () => ({}) };
  };
  const view = (model, source, connected = true) => h(QueryClientProvider, { client },
    h(DevicePicker, { live: { model, model_source: source, connected: true }, connected }));
  const buttons = () => ui.root.findAllByType("button");
  const trigger = () => buttons()[0].props;
  const choices = () => buttons().slice(1).map(button => button.props);
  const pick = index => act(async () => choices()[index].onClick());
  await act(async () => { ui = create(view("D200", "default")); });
  assert.match(trigger()["aria-label"], /Choose device/);
  const menu = ui.root.findByProps({ popover: "auto" });
  assert.equal(trigger().popovertarget, menu.props.id);
  assert.deepEqual(choices().map(p => p.children[0]), ["D200", "D200X"]);
  assert.deepEqual(choices().map(p => p["aria-pressed"]), [false, false]);
  await pick(0); // explicitly choosing the fallback model must still save it
  act(() => ui.update(view("D200", "manual")));
  assert.deepEqual(choices().map(p => p["aria-pressed"]), [true, false]);
  await pick(0);
  await pick(1);
  act(() => ui.update(view("D200X", "manual")));
  assert.match(trigger()["aria-label"], /D200X/);
  assert.deepEqual(choices().map(p => p["aria-pressed"]), [false, true]);
  act(() => ui.update(view("D200X", "manual", false)));
  assert.equal(trigger().disabled, true);
  await pick(0);
  assert.deepEqual(calls, ["D200", "D200X"].map(device_model =>
    ["api/settings", "PUT", { values: { device_model } }]));
  assert.deepEqual(reads, ["deck", "settings", "deck", "settings"]);
});

test("without anchor positioning the menu opens 4px under the button, from its left edge and as wide", async (t) => {
  const vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  const { DevicePicker } = await vite.ssrLoadModule("/src/shared/deck/DevicePicker.jsx");
  const props = {};
  let ui;
  t.after(async () => { act(() => ui?.unmount()); await vite.close(); });
  const createNodeMock = () => ({ style: { setProperty: (k, v) => { props[k] = v; } } });
  await act(async () => {
    ui = create(h(QueryClientProvider, { client: new QueryClient() },
      h(DevicePicker, { live: { model: "D200X", model_source: "manual", connected: true }, connected: true })), { createNodeMock });
  });
  const trigger = ui.root.findAllByType("button")[0];
  const rect = { top: 12, bottom: 44, left: 922, right: 1017, width: 95 };
  act(() => trigger.props.onClick({ currentTarget: { getBoundingClientRect: () => rect } }));
  assert.deepEqual(props, { "--menu-top": "48px", "--menu-left": "922px", "--menu-width": "95px" });
});
