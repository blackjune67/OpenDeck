import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("production build creates embedded assets, skips identical files and refreshes stale output", t => {
  const root = mkdtempSync(join(tmpdir(), "opendeck-build-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const cwd = join(root, "dashboard_ui");
  for (const file of ["src", "index.html", "package.json", "vite.config.js", "build.mjs"]) {
    cpSync(file, join(cwd, file), { recursive: true });
  }
  symlinkSync(join(process.cwd(), "node_modules"), join(cwd, "node_modules"), "dir");
  const build = () => execFileSync("npm", ["run", "build"], { cwd });
  const files = ["index.html", "assets/index.css", "assets/index.js"].map(file =>
    join(root, "dashboard_dist", file));
  const timestamps = () => files.map(file => statSync(file, { bigint: true }).mtimeNs);
  build();
  const times = timestamps();
  const js = readFileSync(files[2], "utf8");
  for (const key of ["home.folderFull", "quick.title", "quick.full", "bin.full"]) {
    assert.ok(js.includes(key), key);
  }
  build();
  assert.deepEqual(timestamps(), times);
  writeFileSync(files[2], "stale");
  build();
  assert.equal(readFileSync(files[2], "utf8"), js);
  assert.deepEqual(timestamps().slice(0, 2), times.slice(0, 2));
});
