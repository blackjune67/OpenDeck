import assert from "node:assert/strict";
import test from "node:test";
import { effective, move, sectorChoices, toggle } from "../src/domain/marketSettings.js";
import { draftProblems } from "../src/domain/settingsForm.js";

test("market edits preserve order, bounds and legacy choices", () => {
  const options = ["top", "macro", "portfolio"];
  const spec = { options, default: options, min: 1, max: 3 };
  assert.deepEqual(effective(spec, ["unknown"]), options);
  assert.deepEqual(effective(spec, ["macro", "macro", "top"]), ["macro", "top"]);
  assert.deepEqual(toggle(["top"], "top", spec), ["top"]);
  assert.deepEqual(toggle(options, "more", spec), options);
  assert.deepEqual(move(options, 2, 0), ["portfolio", "top", "macro"]);
  assert.deepEqual(options, spec.default);
  assert.deepEqual(sectorChoices(null, ["은행"], ["자동차"], ["호텔,레스토랑,레저", "은행"], ""),
                   ["은행", "자동차", "호텔,레스토랑,레저"]);
});

test("market validation checks whole changed lists and skips untouched legacy fields", () => {
  const schema = ["market.portfolio", "market.sectors"].map((path) => ({ path, group: "market", type: "string_list", max: 10 }));
  for (const bad of [["005930","005930"], ["00593"], ["AAPL"], [5930], Array(11).fill("005930")]) {
    assert.ok(draftProblems(schema, { "market.portfolio": bad })["market.portfolio"]);
  }
  assert.deepEqual(draftProblems(schema, { "market.sectors": ["호텔,레스토랑,레저"] }), {});
  assert.deepEqual(draftProblems(schema, { "market.portfolio": ["005930"] }), {});
});
