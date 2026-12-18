// Architecture tests:
// 1. the layer table itself, allowed and forbidden cases;
// 2. every rule against the real src/;
// 3. every rule against a small fixture project, once clean and once with a planted
//    violation, so a rule that silently stops matching is noticed.
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { architectureRules, globalUses, layerOf, mayImport, moduleReferences } from "./architecture.rules.mjs";

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const TSCONFIG = path.join(ROOT, "..", "tsconfig.architecture.json");

test("layer table: allowed imports", () => {
  for (const [from, to] of [
    ["src/app/main.jsx", "src/features/profiles/ProfilesPage.jsx"],
    ["src/app/main.jsx", "src/styles/styles.css"],
    ["src/domain/quickSetup.js", "src/domain/folderTransfer.js"],
    ["src/shared/live/live.jsx", "src/shared/deck/queries.js"],
    ["src/shared/deck/queries.js", "src/domain/deckSlots.js"],
    ["src/features/status/StatusPage.jsx", "src/shared/deck/queries.js"],
    ["src/features/profiles/ProfilesPage.jsx", "src/features/profiles/DeviceEditor.jsx"],
    ["src/features/profiles/DeviceEditor.jsx", "src/features/profiles/deck-inputs/Inspector.jsx"],
    ["src/features/profiles/DeviceEditor.jsx", "src/features/profiles/home-editor/FolderEditor.jsx"],
    ["src/features/profiles/deck-inputs/Inspector.jsx", "src/features/profiles/app-picker/AppPicker.jsx"],
    ["src/features/profiles/home-editor/QuickSetup.jsx", "src/features/profiles/app-picker/AppPicker.jsx"],
    ["src/features/profiles/deck-inputs/Knob.jsx", "src/shared/deck/slotLabels.js"],
    ["src/features/status/StatusPage.jsx", "src/shared/deck/slotLabels.js"],
  ]) assert.ok(mayImport(from, to), `${from} → ${to}`);
});

test("layer table: forbidden imports", () => {
  for (const [from, to] of [
    ["src/domain/profileDraft.js", "src/shared/api/client.js"],
    ["src/domain/profileDraft.js", "src/shared/deck/slotLabels.js"],
    ["src/shared/deck/DevicePicker.jsx", "src/features/settings/SettingsPage.jsx"],
    ["src/shared/ui/Icon.jsx", "src/app/Layout.jsx"],
    ["src/features/status/StatusPage.jsx", "src/features/profiles/ProfilesPage.jsx"],
    ["src/features/profiles/deck-inputs/Inspector.jsx", "src/features/profiles/home-editor/FolderEditor.jsx"],
    ["src/features/profiles/home-editor/FolderEditor.jsx", "src/features/profiles/deck-inputs/Cap.jsx"],
    ["src/features/profiles/app-picker/AppPicker.jsx", "src/features/profiles/deck-inputs/Cap.jsx"],
    ["src/features/settings/SettingsPage.jsx", "src/styles/styles.css"],
    ["src/features/settings/SettingsPage.jsx", "src/app/main.jsx"],
  ]) assert.ok(!mayImport(from, to), `${from} ↛ ${to}`);
  assert.deepEqual(layerOf("src/features/profiles/ProfilesPage.jsx"), { layer: "features", feature: "profiles", part: null });
});

test("reference scan sees what ArchUnitTS does not: re-exports, dynamic imports, require", () => {
  const refs = moduleReferences("x.jsx", `
    import a from "./a.js";
    export { b } from "./b.js";
    export * from "./c.js";
    const d = () => import("./d.js");
    const e = require("./e.js");
    const f = import(name);
  `);
  assert.deepEqual(refs.map((r) => `${r.kind}:${r.spec}`), [
    "import:./a.js", "re-export:./b.js", "re-export:./c.js", "dynamic:./d.js", "dynamic:./e.js", "dynamic:null",
  ]);
  assert.deepEqual(globalUses("x.js", "const a = window.x; o.document = 1; const { crypto: c } = o; fetch(u);").sort(), ["fetch", "window"]);
});

test("the real dashboard source follows every architecture rule", async () => {
  for (const rule of architectureRules(TSCONFIG)) {
    const violations = await rule.check();
    const detail = rule.explain ? rule.explain().join("\n") : JSON.stringify(violations, null, 1).slice(0, 2000);
    assert.equal(violations.length, 0, `${rule.name}\n${detail}`);
  }
});

// ---- fixture project: clean, then one planted violation per rule ----
const CLEAN = {
  "src/domain/a.js": `import { b } from "./b.js"; export const a = () => b;`,
  "src/domain/b.js": `export const b = 1;`,
  "src/shared/api/client.js": `import { a } from "../../domain/a.js"; export const get = () => fetch(String(a()));`,
  "src/features/status/Page.jsx": `import React from "react"; import { get } from "../../shared/api/client.js"; export default () => get;`,
  "src/features/settings/Page.jsx": `import React from "react"; export default () => null;`,
  "src/features/profiles/Page.jsx": `import Tab from "./deck-inputs/Tab.jsx"; import Home from "./home-editor/Home.jsx"; export default [Tab, Home];`,
  "src/features/profiles/labels.js": `export const label = "x";`,
  "src/features/profiles/deck-inputs/Tab.jsx": `import Picker from "../app-picker/Picker.jsx"; import { label } from "../labels.js"; export default [Picker, label];`,
  "src/features/profiles/home-editor/Home.jsx": `import Picker from "../app-picker/Picker.jsx"; export default Picker;`,
  "src/features/profiles/app-picker/Picker.jsx": `import { get } from "../../../shared/api/client.js"; export default get;`,
  "src/app/main.jsx": `import S from "../features/status/Page.jsx"; import P from "../features/profiles/Page.jsx"; import "../styles/app.css"; export default [S, P];`,
  "src/styles/app.css": `body {}`,
};

// [the rule expected to fail, file, content]
const PLANTED = [
  ["src/domain/** does not depend on src/shared/**", "src/domain/c.js", `import { get } from "../shared/api/client.js"; export default get;`],
  ["src/domain/** does not depend on src/features/**", "src/domain/c.js", `import x from "../features/profiles/labels.js"; export default x;`],
  ["src/shared/** does not depend on src/features/**", "src/shared/x.js", `import x from "../features/profiles/labels.js"; export default x;`],
  ["src/features/** does not depend on src/app/**", "src/features/settings/X.jsx", `import m from "../../app/main.jsx"; export default m;`],
  ["src/features/status/** does not depend on src/features/profiles/**", "src/features/status/X.jsx", `import p from "../profiles/Page.jsx"; export default p;`],
  ["src/features/profiles/deck-inputs/** does not depend on src/features/profiles/home-editor/**", "src/features/profiles/deck-inputs/X.jsx", `import h from "../home-editor/Home.jsx"; export default h;`],
  ["src/features/profiles/home-editor/** does not depend on src/features/profiles/deck-inputs/**", "src/features/profiles/home-editor/X.jsx", `import t from "../deck-inputs/Tab.jsx"; export default t;`],
  ["src/features/profiles/app-picker/** does not depend on src/features/profiles/deck-inputs/**", "src/features/profiles/app-picker/X.jsx", `import t from "../deck-inputs/Tab.jsx"; export default t;`],
  ["src/has no import cycles", "src/domain/b.js", `import { a } from "./a.js"; export const b = 1; export const c = a;`],
  ["every reference (re-exports, dynamic imports, packages) follows the layer rules", "src/shared/y.js", `export { default } from "../features/profiles/labels.js";`],
  ["every reference (re-exports, dynamic imports, packages) follows the layer rules", "src/domain/c.js", `export const load = () => import("../shared/api/client.js");`],
  ["every reference (re-exports, dynamic imports, packages) follows the layer rules", "src/domain/c.js", `import React from "react"; export default React;`],
  ["every reference (re-exports, dynamic imports, packages) follows the layer rules", "src/domain/c.js", `export const save = (k) => localStorage.setItem(k, "1");`],
  ["every reference (re-exports, dynamic imports, packages) follows the layer rules", "src/features/settings/Y.jsx", `import x from "left-pad"; export default x;`],
];
// "src has no import cycles" is the cycle rule's name with the folder spelled as above.
const ruleName = (n) => n === "src/has no import cycles" ? "src has no import cycles" : n;

function fixture(extra = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "arch-fixture-"));
  fs.writeFileSync(path.join(dir, "tsconfig.json"), JSON.stringify({
    compilerOptions: { allowJs: true, jsx: "react-jsx", module: "esnext", moduleResolution: "bundler", noEmit: true }, include: ["src"],
  }));
  for (const [rel, text] of Object.entries({ ...CLEAN, ...extra })) {
    fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
    fs.writeFileSync(path.join(dir, rel), text);
  }
  return { tsconfig: path.join(dir, "tsconfig.json"), cleanup: () => fs.rmSync(dir, { recursive: true, force: true }) };
}

async function failing(tsconfig) {
  const out = [];
  for (const rule of architectureRules(tsconfig)) if ((await rule.check()).length) out.push(rule.name);
  return out;
}

test("the fixture project passes every rule as written", async (t) => {
  const f = fixture();
  t.after(f.cleanup);
  assert.deepEqual(await failing(f.tsconfig), []);
});

test("each planted violation is caught by the rule written for it", async () => {
  const names = new Set(architectureRules(TSCONFIG).map((r) => r.name));
  for (const [rule, file, text] of PLANTED) {
    assert.ok(names.has(ruleName(rule)), `unknown rule: ${rule}`);
    const f = fixture({ [file]: text });
    try {
      const failed = await failing(f.tsconfig);
      assert.ok(failed.includes(ruleName(rule)), `${file} should break "${rule}", broke: ${JSON.stringify(failed)}`);
    } finally {
      f.cleanup();
    }
  }
});
