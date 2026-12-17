// The dashboard language survives the agentdeck → opendeck rename of its storage key.
import assert from "node:assert/strict";
import test from "node:test";
import { createServer } from "vite";

let vite;
let storedLang;
test.before(async () => {
  vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" });
  ({ storedLang } = await vite.ssrLoadModule("/src/shared/i18n/i18n.jsx"));
});
test.after(() => vite.close());

const storage = (items) => {
  const m = new Map(Object.entries(items));
  return {
    map: m,
    getItem: (k) => (m.has(k) ? m.get(k) : null),
    setItem: (k, v) => m.set(k, String(v)),
    removeItem: (k) => m.delete(k),
  };
};

test("a language chosen under the old key moves to the new key once", () => {
  const s = storage({ "agentdeck.lang": "ko" });
  assert.equal(storedLang(s), "ko");
  assert.deepEqual(Object.fromEntries(s.map), { "opendeck.lang": "ko" });
  assert.equal(storedLang(s), "ko");
});

test("the new key wins over the old one, and the old key is removed either way", () => {
  const s = storage({ "agentdeck.lang": "ko", "opendeck.lang": "en" });
  assert.equal(storedLang(s), "en");
  assert.deepEqual(Object.fromEntries(s.map), { "opendeck.lang": "en" });
  const bad = storage({ "agentdeck.lang": "fr" });
  assert.equal(storedLang(bad), null);
  assert.deepEqual(Object.fromEntries(bad.map), {});
  assert.equal(storedLang(storage({})), null);
});
