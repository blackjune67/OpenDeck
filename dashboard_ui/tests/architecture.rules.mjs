// Architecture rules for dashboard_ui/src, checked with ArchUnitTS (npm "archunit").
// See architecture.test.mjs.
//
// Layers: app → features → shared → domain. Inside features, each top-level feature only
// imports itself; inside profiles, the two parts (deck-inputs, home-editor) do not import
// each other, and both may use app-picker and the profiles root. The root (DeviceEditor)
// composes both into one editor and hands pieces across through props.
//
// ArchUnitTS reads only `import … from` declarations and ignores package imports, so two
// adhereTo rules parse each file with TypeScript to also cover `export … from`, dynamic
// `import()`, `require()`, package imports and browser globals. Limits: imports built from
// non-literal strings and globals reached through aliases (const w = globalThis) are not seen.
import fs from "node:fs";
import path from "node:path";
import ts from "typescript";
import { projectFiles } from "archunit";

const PACKAGES = ["react", "react-dom/client", "@tanstack/react-query", "@tanstack/react-router"];
// Things domain code must not touch: the UI framework, the network, the page and storage.
export const BROWSER_GLOBALS = [
  "window", "document", "fetch", "crypto", "localStorage", "sessionStorage", "navigator",
  "EventSource", "XMLHttpRequest", "globalThis", "location", "history", "Image",
];
export const PROFILE_PARTS = ["deck-inputs", "home-editor", "app-picker"];

// "src/features/profiles/deck-inputs/X.jsx" → { layer: "features", feature: "profiles", part: "deck-inputs" }
export function layerOf(rel) {
  const p = rel.split(/[\\/]/);
  if (p[0] !== "src") return { layer: "outside" };
  const layer = p.length > 2 ? p[1] : "root";
  if (layer !== "features") return { layer };
  const feature = p[2];
  const part = feature === "profiles" && PROFILE_PARTS.includes(p[3]) && p.length > 4 ? p[3] : null;
  return { layer, feature, part };
}

// May a file at `from` import a file at `to`? Both are paths relative to dashboard_ui.
export function mayImport(from, to) {
  const a = layerOf(from), b = layerOf(to);
  if (b.layer === "styles") return a.layer === "app" || a.layer === "styles";
  switch (a.layer) {
    case "app": return ["app", "features", "shared", "domain"].includes(b.layer);
    case "domain": return b.layer === "domain";
    case "shared": return b.layer === "shared" || b.layer === "domain";
    case "features":
      if (b.layer === "shared" || b.layer === "domain") return true;
      if (b.layer !== "features" || a.feature !== b.feature) return false;
      // Inside one feature: a tab may use itself, the feature root and app-picker.
      if (!a.part) return true;
      return b.part === a.part || b.part === null || b.part === "app-picker" && a.part !== "app-picker";
    default: return false;
  }
}

export function mayUsePackage(from, pkg) {
  const { layer } = layerOf(from);
  return layer !== "domain" && PACKAGES.includes(pkg);
}

// Every module specifier in a file: static imports, re-exports, dynamic import() and require().
export function moduleReferences(file, content) {
  const src = ts.createSourceFile(file, content, ts.ScriptTarget.Latest, true, file.endsWith("x") ? ts.ScriptKind.JSX : ts.ScriptKind.JS);
  const out = [];
  const visit = (n) => {
    if ((ts.isImportDeclaration(n) || ts.isExportDeclaration(n)) && n.moduleSpecifier && ts.isStringLiteral(n.moduleSpecifier)) {
      out.push({ kind: ts.isImportDeclaration(n) ? "import" : "re-export", spec: n.moduleSpecifier.text });
    } else if (ts.isCallExpression(n) && (n.expression.kind === ts.SyntaxKind.ImportKeyword ||
      (ts.isIdentifier(n.expression) && n.expression.text === "require"))) {
      const arg = n.arguments[0];
      out.push(arg && ts.isStringLiteralLike(arg)
        ? { kind: "dynamic", spec: arg.text }
        : { kind: "dynamic", spec: null }); // a computed specifier cannot be checked
    }
    ts.forEachChild(n, visit);
  };
  visit(src);
  return out;
}

// Free uses of the browser globals above (a.b.window is a property, not a use).
export function globalUses(file, content, names = BROWSER_GLOBALS) {
  const src = ts.createSourceFile(file, content, ts.ScriptTarget.Latest, true, file.endsWith("x") ? ts.ScriptKind.JSX : ts.ScriptKind.JS);
  const found = new Set();
  const visit = (n) => {
    if (ts.isIdentifier(n) && names.includes(n.text)) {
      const p = n.parent;
      const isProperty = (ts.isPropertyAccessExpression(p) && p.name === n) || (ts.isPropertyAssignment(p) && p.name === n) ||
        (ts.isMethodDeclaration(p) && p.name === n) || (ts.isBindingElement(p) && p.propertyName === n);
      if (!isProperty) found.add(n.text);
    }
    ts.forEachChild(n, visit);
  };
  visit(src);
  return [...found];
}

// The problems with one file's references, as text; empty when it is fine.
export function referenceProblems(root, rel, content) {
  const problems = [];
  for (const { kind, spec } of moduleReferences(rel, content)) {
    if (spec === null) { problems.push(`${rel}: ${kind} import with a computed path`); continue; }
    if (spec.startsWith(".") || spec.startsWith("/")) {
      const abs = spec.startsWith("/") ? path.join(root, spec) : path.resolve(root, path.dirname(rel), spec);
      const to = path.relative(root, abs).split(path.sep).join("/");
      if (!fs.existsSync(abs)) problems.push(`${rel}: ${kind} of missing file ${spec}`);
      else if (!mayImport(rel, to)) problems.push(`${rel}: ${kind} of ${to} crosses a boundary`);
    } else if (!mayUsePackage(rel, spec)) {
      problems.push(`${rel}: ${kind} of package ${spec} is not allowed here`);
    }
  }
  if (layerOf(rel).layer === "domain") {
    const used = globalUses(rel, content);
    if (used.length) problems.push(`${rel}: domain code uses ${used.join(", ")}`);
  }
  return problems;
}

const FOLDER_BANS = [
  ["src/domain/**", ["src/app/**", "src/features/**", "src/shared/**", "src/styles/**"]],
  ["src/shared/**", ["src/app/**", "src/features/**", "src/styles/**"]],
  ["src/features/**", ["src/app/**", "src/styles/**"]],
  ["src/features/status/**", ["src/features/settings/**", "src/features/profiles/**"]],
  ["src/features/settings/**", ["src/features/status/**", "src/features/profiles/**"]],
  ["src/features/profiles/**", ["src/features/status/**", "src/features/settings/**"]],
  ["src/features/profiles/deck-inputs/**", ["src/features/profiles/home-editor/**"]],
  ["src/features/profiles/home-editor/**", ["src/features/profiles/deck-inputs/**"]],
  ["src/features/profiles/app-picker/**", ["src/features/profiles/deck-inputs/**", "src/features/profiles/home-editor/**"]],
];

// Each rule: { name, check() → violations[] }. tsconfig decides the project root.
export function architectureRules(tsconfig) {
  const root = path.dirname(path.resolve(tsconfig));
  const files = () => projectFiles(tsconfig);
  const opts = { allowEmptyTests: true };
  const rules = [];
  for (const [from, bans] of FOLDER_BANS) {
    for (const ban of bans) {
      rules.push({
        name: `${from} does not depend on ${ban}`,
        check: () => files().inFolder(from).shouldNot().dependOnFiles().inFolder(ban).check(opts),
      });
    }
  }
  rules.push({
    name: "src has no import cycles",
    check: () => files().inFolder("src/**").should().haveNoCycles().check(opts),
  });
  rules.push({
    name: "every reference (re-exports, dynamic imports, packages) follows the layer rules",
    check: () => files().inFolder("src/**").withName(/\.(js|jsx|mjs)$/).should()
      // FileInfo.content is read relative to the process's working directory in archunit 2.5.5,
      // not to the tsconfig, so read the file from the project root ourselves.
      .adhereTo((f) => referenceProblems(root, f.path, fs.readFileSync(path.join(root, f.path), "utf8")).length === 0,
        "reference crosses a layer boundary")
      .check(opts),
    // Text for a failure message; archunit only reports the file.
    explain: () => listFiles(root).flatMap((rel) => referenceProblems(root, rel, fs.readFileSync(path.join(root, rel), "utf8"))),
  });
  return rules;
}

export function listFiles(root, dir = "src") {
  return fs.readdirSync(path.join(root, dir), { withFileTypes: true }).flatMap((e) => {
    const rel = `${dir}/${e.name}`;
    if (e.isDirectory()) return listFiles(root, rel);
    return /\.(js|jsx|mjs)$/.test(e.name) ? [rel] : [];
  });
}
