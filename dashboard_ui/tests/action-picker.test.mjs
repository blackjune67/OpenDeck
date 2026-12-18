// Even a stale action catalog must not offer a direct profile target.
import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

const deck = {
  actions: [
    { id: "none", label: "None", directional: true, prefix: false },
    { id: "profile_next", label: "Switch profile", directional: false, prefix: false },
    { id: "profile", label: "Switch to profile", directional: false, prefix: true },
    { id: "volume_up", label: "Volume up", directional: true, prefix: false },
  ],
  profiles: { items: [{ id: "A", name: "Work" }, { id: "B", name: "Home" }, { id: "C", name: "Games" }] },
};

let vite;
let ActionPicker;
let LangProvider;
let actionName;
let makeT;
test.before(async () => {
  // The picker reads the browser language; pin it so the labels are the English ones.
  Object.defineProperty(globalThis, "navigator", { value: { language: "en-US" }, configurable: true });
  vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  ({ ActionPicker } = await vite.ssrLoadModule("/src/features/profiles/deck-inputs/ActionPicker.jsx"));
  ({ actionName } = await vite.ssrLoadModule("/src/shared/deck/slotLabels.js"));
  ({ LangProvider, makeT } = await vite.ssrLoadModule("/src/shared/i18n/i18n.jsx"));
});
test.after(() => vite.close());

const options = (slot, value) => {
  const html = renderToStaticMarkup(h(LangProvider, null, h(ActionPicker, { slot, value, deck, onChange() {} })));
  // The list's rows: role="option" with the value and the label the user reads.
  return [...html.matchAll(/role="option" data-value="([^"]*)"[^>]*><span class="select-option-label">([^<]*)<\/span>/g)].map((m) => [m[1], m[2]]);
};

test("presses offer a single Switch profile and no per-profile entries", () => {
  for (const slot of ["btn:0", "phys:0", "knob:0:press"]) {
    const list = options(slot, "none");
    assert.deepEqual(list.filter(([id]) => id.startsWith("profile")), [["profile_next", "Switch profile"]], slot);
  }
});

test("old targets are unassigned and never listed, even with a stale catalog", () => {
  for (const slot of ["btn:10", "phys:1", "knob:2:press"]) {
    for (const value of ["profile:B", "profile:Z"]) {
      const list = options(slot, value);
      assert.deepEqual(list.filter(([id]) => id.startsWith("profile")), [["profile_next", "Switch profile"]]);
      for (const lang of ["ko", "en"]) assert.equal(actionName(value, deck, makeT(lang)), null);
    }
  }
});

test("knob turns never offer switching profiles", () => {
  assert.ok(!options("knob:0:left", "none").some(([id]) => id.startsWith("profile")));
});

test("the assigned action reads as Switch profile in both languages", () => {
  assert.equal(actionName("profile_next", deck, makeT("en")), "Switch profile");
  assert.equal(actionName("profile_next", deck, makeT("ko")), "프로필 전환");
});

test("None reads as Key off on keys and Not assigned on buttons and knobs; the saved value stays none", () => {
  assert.deepEqual(options("btn:4", "none").slice(0, 2), [["", "Page default"], ["none", "Key off"]]);
  assert.deepEqual(options("phys:0", "none").find(([id]) => id === "none"), ["none", "Not assigned"]);
  assert.deepEqual(options("knob:1:press", "none").find(([id]) => id === "none"), ["none", "Not assigned"]);
  const ko = makeT("ko");
  assert.equal(ko("action.keyOff"), "키 끄기");
  assert.equal(ko("profiles.none"), "지정 안 함");
});
