import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { createServer } from "vite";
import { GAP, MARGIN, placeList } from "../src/shared/ui/listPlacement.js";

const box = (left, top, width, height) => ({ left, top, width, height, right: left + width, bottom: top + height });
const view = { width: 1280, height: 800 };

test("a list opens 4px under its field, from its left edge and as wide as it", () => {
  const at = placeList(box(100, 200, 280, 36), view, { height: 240 });
  assert.deepEqual(at, { left: 100, top: 200 + 36 + GAP, width: 280, maxHeight: 800 - MARGIN - 240, side: "bottom" });
});

test("near the right edge it ends at the field's right edge, then stays 8px inside the window", () => {
  // The app menu is 300px from a 120px button at the right edge: end at the button's right.
  const right = placeList(box(1100, 100, 120, 30), view, { width: 300, height: 200 });
  assert.equal(right.left, 1220 - 300);
  assert.equal(right.width, 300);
  // Wider than the window: it keeps 8px on both sides.
  const wide = placeList(box(4, 100, 380, 36), { width: 390, height: 800 }, { width: 600, height: 200 });
  assert.equal(wide.left, MARGIN);
  assert.equal(wide.width, 390 - 2 * MARGIN);
  // Never narrower than the field.
  assert.equal(placeList(box(10, 10, 400, 36), view, { width: 300, height: 100 }).width, 400);
});

test("short of room it shrinks first and opens above only when below cannot show a row", () => {
  // 120px below: shrink to fit.
  const shrunk = placeList(box(100, 800 - MARGIN - GAP - 120 - 36, 200, 36), view, { height: 300 });
  assert.equal(shrunk.side, "bottom");
  assert.equal(shrunk.maxHeight, 120);
  // 30px below, not one 44px row: above, 4px over the field.
  const field = box(100, 800 - MARGIN - GAP - 30 - 36, 200, 36);
  const up = placeList(field, view, { height: 300 });
  assert.equal(up.side, "top");
  assert.equal(up.top, field.top - GAP - 300);
  // A list with a search box and tabs needs more than one row to be usable.
  assert.equal(placeList(box(100, 800 - MARGIN - GAP - 100 - 36, 200, 36), view, { height: 400, minHeight: 130 }).side, "top");
});

let vite, Select;
test.before(async () => {
  vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  ({ Select } = await vite.ssrLoadModule("/src/shared/ui/Select.jsx"));
});
test.after(() => vite.close());

const options = [
  { value: "a", label: "Apple" },
  { value: "b", label: "Banana", disabled: true },
  { value: "c", label: "Cherry", group: "Later" },
  { value: "d", label: "Date", group: "Later" },
];

function mount(props = {}) {
  const changes = [];
  let ui;
  const render = (more = {}) => h(Select, { label: "Fruit", value: "a", options, onChange: (v) => changes.push(v), ...props, ...more });
  act(() => { ui = create(render()); });
  const field = () => ui.root.findByProps({ role: "combobox" });
  const key = (k, extra = {}) => {
    let stopped = false, prevented = false;
    act(() => field().props.onKeyDown({ key: k, preventDefault() { prevented = true; }, stopPropagation() { stopped = true; }, ...extra }));
    return { stopped, prevented };
  };
  const active = () => field().props["aria-activedescendant"];
  const rows = () => ui.root.findAll((n) => n.props?.role === "option" && typeof n.type === "string");
  return { ui, field, key, active, rows, changes, update: (more) => act(() => ui.update(render(more))) };
}

test("the field names itself, its value and its list; groups and the current value are marked", () => {
  const s = mount();
  const f = s.field();
  assert.equal(f.props.type, "button");
  assert.equal(f.props["aria-label"], "Fruit");
  assert.equal(f.props["aria-haspopup"], "listbox");
  assert.equal(f.props["aria-expanded"], false);
  assert.equal(f.props.value, "a");
  const list = s.ui.root.findByProps({ role: "listbox" });
  assert.equal(list.props.id, f.props["aria-controls"]);
  assert.deepEqual(s.rows().map((r) => r.props["aria-selected"]), [true, false, false, false]);
  assert.equal(s.rows()[1].props["aria-disabled"], true);
  const group = s.ui.root.findByProps({ role: "group" });
  assert.equal(s.ui.root.findByProps({ id: group.props["aria-labelledby"] }).children.join(""), "Later");
});

test("arrows, Home, End and typing move past disabled choices; Enter commits once", () => {
  const s = mount();
  s.key("ArrowDown");
  assert.equal(s.field().props["aria-expanded"], true);
  assert.match(s.active(), /-0$/, "opens on the current value");
  s.key("ArrowDown");
  assert.match(s.active(), /-2$/, "Banana is disabled");
  s.key("End");
  assert.match(s.active(), /-3$/);
  s.key("Home");
  assert.match(s.active(), /-0$/);
  s.key("d");
  assert.match(s.active(), /-3$/, "typing finds Date");
  assert.deepEqual(s.changes, [], "moving changes nothing");
  s.key("Enter");
  assert.deepEqual(s.changes, ["d"]);
  assert.equal(s.field().props["aria-expanded"], false);
});

test("Escape, Tab, a click elsewhere and choosing the same value change nothing; Escape stays in the list", () => {
  const s = mount();
  s.key("Enter");
  s.key("ArrowDown");
  const esc = s.key("Escape");
  assert.ok(esc.stopped && esc.prevented, "a dialog around it does not close");
  assert.equal(s.field().props["aria-expanded"], false);
  s.key(" ");
  s.key("ArrowDown");
  const tab = s.key("Tab");
  assert.equal(tab.prevented, false, "Tab moves on");
  assert.equal(s.field().props["aria-expanded"], false);
  act(() => s.field().props.onClick());
  act(() => s.rows()[0].props.onClick());
  act(() => s.field().props.onClick());
  act(() => s.rows()[1].props.onClick());
  assert.deepEqual(s.changes, [], "same value and a disabled choice");
  act(() => s.rows()[2].props.onClick());
  assert.deepEqual(s.changes, ["c"]);
});

test("other choices or a disabled field close an open list without choosing", () => {
  const s = mount();
  act(() => s.field().props.onClick());
  s.update({ options: options.slice(2) });
  assert.equal(s.field().props["aria-expanded"], false);
  act(() => s.field().props.onClick());
  s.update({ options: options.slice(2), disabled: true });
  assert.equal(s.field().props["aria-expanded"], false);
  act(() => s.field().props.onClick());
  assert.equal(s.field().props["aria-expanded"], false, "a disabled field does not open");
  assert.deepEqual(s.changes, []);
});

test("a settings choice sends text for enum and a number for enum_int", async () => {
  const { Field } = await vite.ssrLoadModule("/src/features/settings/Field.jsx");
  const got = [];
  let ui;
  for (const spec of [{ path: "log_level", type: "enum", options: ["INFO", "ERROR"] }, { path: "device_brightness", type: "enum_int", options: [20, 50] }]) {
    act(() => { ui = create(h(Field, { spec, id: spec.path, value: spec.options[0], label: spec.path, onChange: (v) => got.push(v) })); });
    const field = ui.root.findByProps({ role: "combobox" });
    act(() => field.props.onClick());
    const last = ui.root.findAll((n) => n.props?.role === "option" && typeof n.type === "string").at(-1);
    act(() => last.props.onClick());
    act(() => ui.unmount());
  }
  assert.deepEqual(got, ["ERROR", 50]);
});
