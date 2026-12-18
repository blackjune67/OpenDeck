import assert from "node:assert/strict";
import test from "node:test";
import { QueryClient } from "@tanstack/react-query";
import { HttpError, readJson, requestJson, sendJson } from "../src/shared/api/client.js";

// A fake fetch that records requests and answers from a queue.
function fakeFetch(...answers) {
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url, init });
    const { status = 200, body = {} } = answers.shift();
    return {
      ok: status >= 200 && status < 300,
      status,
      json: async () => (typeof body === "string" ? JSON.parse(body) : body),
    };
  };
  return calls;
}

test("reads throw an HttpError that keeps the message format and status", async () => {
  fakeFetch({ status: 503, body: { error: "busy" } });
  await assert.rejects(readJson("api/deck"), (e) => e instanceof HttpError && e.message === "api/deck: HTTP 503" && e.status === 503);
  const calls = fakeFetch({ body: { ok: true } });
  assert.deepEqual(await readJson("api/status"), { ok: true });
  assert.deepEqual(calls[0].init, { method: "GET" });
});

test("a failed refetch keeps the last good data instead of caching the error body", async () => {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  fakeFetch({ body: { revision: 1 } }, { status: 503, body: { error: "busy" } });
  await qc.fetchQuery({ queryKey: ["deck"], queryFn: () => readJson("api/deck") });
  await assert.rejects(qc.fetchQuery({ queryKey: ["deck"], queryFn: () => readJson("api/deck"), staleTime: 0 }));
  assert.deepEqual(qc.getQueryData(["deck"]), { revision: 1 });
});

test("writes resolve with status and the server's error body for forms", async () => {
  const calls = fakeFetch({ status: 422, body: { error: "invalid", errors: { device_model: "bad" } } });
  const r = await sendJson("PUT", "api/settings", { values: { device_model: "X" } });
  assert.deepEqual(r, { ok: false, status: 422, body: { error: "invalid", errors: { device_model: "bad" } } });
  assert.deepEqual(calls[0].init, {
    method: "PUT", headers: { "Content-Type": "application/json" }, body: '{"values":{"device_model":"X"}}',
  });
  // Bodyless commands keep the JSON header, as the profile screen always sent it.
  const bare = fakeFetch({ body: { profiles: {} } });
  await sendJson("DELETE", "api/trash/B");
  assert.deepEqual(bare[0].init, { method: "DELETE", headers: { "Content-Type": "application/json" }, body: undefined });
});

test("a non-JSON body rejects unless a fallback is given", async () => {
  fakeFetch({ status: 500, body: "<html>" });
  await assert.rejects(sendJson("PUT", "api/settings", {}));
  fakeFetch({ status: 500, body: "<html>" });
  assert.deepEqual(await sendJson("PUT", "api/settings", {}, { fallbackBody: {} }), { ok: false, status: 500, body: {} });
});

test("app requests GET without a body and POST JSON with one; 404 is recognisable", async () => {
  const calls = fakeFetch({ body: [] }, { status: 404, body: null });
  await requestJson("api/apps");
  await assert.rejects(requestJson("api/apps/pick", { method: "POST", body: { path: "/x" } }), (e) => e.status === 404);
  assert.deepEqual(calls[0].init, { method: "GET" });
  assert.deepEqual(calls[1].init, { method: "POST", headers: { "Content-Type": "application/json" }, body: '{"path":"/x"}' });
});
