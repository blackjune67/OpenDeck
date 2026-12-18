// Machine SSH connection: next steps, disconnect notices, and the check / trust / key install
// flows under a machine row. The password must leave only in the one install request.
import assert from "node:assert/strict";
import test from "node:test";
import { createElement as h } from "react";
import { act, create } from "react-test-renderer";
import { createServer } from "vite";
import { hasAddress, nextAlerts, nextStep } from "../src/domain/machineConnection.js";

const store = {};
globalThis.localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = String(v); } };

test("a failed result offers the step that fixes it", () => {
  assert.equal(nextStep(null), null);
  assert.equal(nextStep({ ok: true }), null);
  assert.equal(nextStep({ ok: false, reason: "host_unknown", fingerprint: "SHA256:x" }), "trust");
  assert.equal(nextStep({ ok: false, reason: "host_unknown" }), null, "no fingerprint, nothing to trust");
  assert.equal(nextStep({ ok: false, reason: "host_changed" }), null, "a changed key is never replaced from here");
  assert.equal(nextStep({ ok: false, reason: "key_needed" }), "install");
  assert.equal(nextStep({ ok: false, reason: "wrong_password", left: 2 }), "install");
  assert.equal(nextStep({ ok: false, reason: "locked" }), null);
  assert.equal(nextStep({ ok: false, reason: "password_disabled", public_key: "ssh-ed25519 AAAA opendeck" }), "copyKey");
  assert.equal(nextStep({ ok: false, reason: "refused" }), null);
  for (const a of ["june@100.1.2.3", " studio "]) assert.ok(hasAddress(a), a);
  for (const a of ["", "  ", "local", null, undefined]) assert.ok(!hasAddress(a), String(a));
});

test("a notice is raised once when a connected machine drops, and cleared when it is back", () => {
  let s = { seen: {}, alerts: [] };
  const step = (machines) => { s = nextAlerts(s.seen, s.alerts, machines); return s.alerts; };
  assert.deepEqual(step([{ name: "A", state: "unknown" }, { name: "B", state: "offline", reason: "refused" }]), [], "never connected: no notice");
  assert.deepEqual(step([{ name: "A", state: "online" }, { name: "B", state: "offline", reason: "refused" }]), []);
  assert.deepEqual(step([{ name: "A", state: "offline", reason: "unreachable" }, { name: "B", state: "offline" }]), [{ name: "A", reason: "unreachable" }]);
  assert.deepEqual(step([{ name: "A", state: "offline", reason: "unreachable" }]), [{ name: "A", reason: "unreachable" }], "not repeated");
  assert.equal(s.alerts.length, 1);
  assert.deepEqual(step([{ name: "A", state: "online" }]), [], "back online clears it");
  // A settings change resets every machine to "unknown" until the next probe; that is not a
  // new start: a drop after it is still a drop.
  step([{ name: "A", state: "unknown" }]);
  assert.deepEqual(step([{ name: "A", state: "offline", reason: "refused" }]), [{ name: "A", reason: "refused" }]);
  step([{ name: "A", state: "online" }]);
  step([{ name: "A", state: "offline", reason: "key_needed" }]);
  assert.deepEqual(step([]), [], "a removed machine clears it");
});

let vite;
test.before(async () => { vite = await createServer({ server: { middlewareMode: true, hmr: false }, appType: "custom", logLevel: "silent" }); });
test.after(() => vite.close());

async function setup(t, props) {
  const { default: MachineConnection } = await vite.ssrLoadModule("/src/features/settings/MachineConnection.jsx");
  const requests = [];
  const answers = [];
  globalThis.fetch = async (url, init = {}) => {
    requests.push({ url, method: init.method, raw: init.body, body: init.body && JSON.parse(init.body) });
    const { status = 200, body = {} } = answers.shift() || {};
    return { ok: status < 300, status, json: async () => body };
  };
  let ui;
  const render = (p) => h(MachineConnection, p); // English, the default without a provider
  await act(async () => { ui = create(render(props)); });
  t.after(() => act(() => ui.unmount()));
  const all = (pred) => ui.root.findAll((n) => typeof n.type === "string" && pred(n.props));
  const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));
  const button = (label) => all((p) => p.type === "button").find((n) => text(n).includes(label));
  const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 5)); });
  return {
    ui, requests, answers, all, text, button, settle,
    async click(label) { await act(async () => { await button(label).props.onClick?.({ preventDefault() {} }); }); await settle(); },
    async rerender(p) { await act(async () => { ui.update(render(p)); }); },
    shown: () => text(ui.root),
    password: () => all((p) => p.type === "password")[0],
  };
}

test("no address, no check; a check names the step and offers trust with the fingerprint", async (t) => {
  const none = await setup(t, { ssh: "", mole: false });
  assert.equal(none.ui.toJSON(), null);
  const s = await setup(t, { ssh: " june@new.test ", mole: true });
  s.answers.push({ body: { ok: false, step: "host_key", reason: "host_unknown", detail: "Host key verification failed.", fingerprint: "SHA256:abc", key_type: "ecdsa-sha2-nistp256" } });
  await s.click("Check connection");
  assert.deepEqual(s.requests[0], { url: "api/machines/check", method: "POST", raw: s.requests[0].raw, body: { ssh: "june@new.test", mole: true } });
  assert.match(s.shown(), /Unknown host/);
  assert.match(s.shown(), /SHA256:abc/);
  await s.click("Trust this Mac");
  assert.equal(s.all((p) => p.role === "dialog").length, 1);
  assert.match(s.text(s.all((p) => p.role === "dialog")[0]), /SHA256:abc/);
  assert.match(s.text(s.all((p) => p.role === "dialog")[0]), /ssh-keygen -lf \/etc\/ssh\/ssh_host_ecdsa_key\.pub/, "the file of the key shown");
  s.answers.push({ body: { ok: true, added: true } }, { body: { ok: true, step: "done", summary: { name: "Studio", macos: "15.2", cpu: "Apple M2", memory_gb: 16 }, warning: "mole_missing" } });
  await act(async () => { await s.all((p) => p.role === "dialog")[0].findAllByType("button")[0].props.onClick(); });
  await s.settle();
  assert.deepEqual(s.requests.slice(1).map((r) => [r.url, r.body]), [
    ["api/machines/trust", { ssh: "june@new.test", fingerprint: "SHA256:abc" }],
    ["api/machines/check", { ssh: "june@new.test", mole: true }],
  ]);
  assert.match(s.shown(), /Connected/);
  assert.match(s.shown(), /Studio · macOS 15\.2 · Apple M2 · 16 GB memory/);
  assert.match(s.shown(), /Mole is not on that Mac/);
  // Another address drops the old result.
  await s.rerender({ ssh: "june@other.test", mole: true });
  assert.doesNotMatch(s.shown(), /Connected/);
});

test("the password is sent once, cleared at once, and never kept", async (t) => {
  const s = await setup(t, { ssh: "june@key.test", mole: false });
  s.answers.push({ body: { ok: false, step: "auth", reason: "key_needed", detail: "Permission denied (publickey)." } });
  await s.click("Check connection");
  await s.click("Install key");
  const input = s.password();
  assert.equal(input.props.autoComplete, "off");
  assert.equal(input.props.type, "password");
  await act(async () => { input.props.onChange({ target: { value: "wrong-1" } }); });
  s.answers.push({ body: { ok: false, step: "install", reason: "wrong_password", left: 2 } });
  await act(async () => { await s.all((p) => p.className === "btn btn-primary")[0].props.onClick(); });
  await s.settle();
  assert.deepEqual(s.requests.at(-1).body, { ssh: "june@key.test", password: "wrong-1" });
  assert.equal(s.all((p) => p.role === "dialog").length, 0);
  assert.match(s.shown(), /2 tries left/);
  // Closing the dialog throws away what was typed.
  await s.click("Install key");
  await act(async () => { s.password().props.onChange({ target: { value: "half-typed" } }); });
  await s.click("Cancel");
  await s.click("Install key");
  assert.equal(s.password().props.value, "");
  await act(async () => { s.password().props.onChange({ target: { value: "right-1" } }); });
  s.answers.push({ body: { ok: true, step: "done", installed: true, summary: { name: "Air", macos: "15.1", cpu: "Apple M1", memory_gb: 8 } } });
  await act(async () => { await s.all((p) => p.className === "btn btn-primary")[0].props.onClick(); });
  await s.settle();
  assert.match(s.shown(), /Key installed, connected/);
  assert.equal(s.requests.filter((r) => r.raw?.includes("half-typed")).length, 0, "a cancelled password is never sent");
  assert.equal(s.requests.filter((r) => r.raw?.includes("right-1")).length, 1, "sent exactly once");
  assert.equal(s.requests.filter((r) => r.raw?.includes("wrong-1")).length, 1);
  assert.ok(!JSON.stringify(s.ui.toJSON()).includes("right-1"), "not on the screen");
  assert.ok(!Object.values(store).some((v) => v.includes("right-1") || v.includes("wrong-1")), "not in storage");
});

test("a Mac that refuses passwords shows the public key to copy; busy and lock are explained", async (t) => {
  const s = await setup(t, { ssh: "june@nopass.test", mole: false });
  s.answers.push({ body: { ok: false, step: "auth", reason: "key_needed" } });
  await s.click("Check connection");
  await s.click("Install key");
  await act(async () => { s.password().props.onChange({ target: { value: "pw" } }); });
  s.answers.push({ body: { ok: false, step: "install", reason: "password_disabled", public_key: "ssh-ed25519 AAAAkey opendeck" } });
  await act(async () => { await s.all((p) => p.className === "btn btn-primary")[0].props.onClick(); });
  await s.settle();
  assert.match(s.shown(), /blocks password logins/);
  assert.match(s.shown(), /ssh-ed25519 AAAAkey opendeck/);
  let copied = null;
  Object.defineProperty(globalThis, "navigator", { value: { clipboard: { writeText: async (v) => { copied = v; } } }, configurable: true });
  await s.click("Copy public key");
  assert.equal(copied, "ssh-ed25519 AAAAkey opendeck");
  s.answers.push({ status: 409, body: { error: "busy" } });
  await s.click("Check connection");
  assert.match(s.shown(), /Another check running/);
  s.answers.push({ body: { ok: false, step: "install", reason: "locked", retry_after: 42 } });
  await s.click("Check connection");
  assert.match(s.shown(), /Try again in 42 s/);
});

test("an answer for an address that has since changed is dropped", async (t) => {
  const s = await setup(t, { ssh: "june@a.test", mole: false });
  let release;
  globalThis.fetch = async (url, init = {}) => {
    s.requests.push({ url, body: JSON.parse(init.body) });
    await new Promise((r) => { release = r; });
    return { ok: true, status: 200, json: async () => ({ ok: true, step: "done", summary: { name: "A", macos: "15", cpu: "M1", memory_gb: 8 } }) };
  };
  await act(async () => { s.button("Check connection").props.onClick(); });
  await s.rerender({ ssh: "june@b.test", mole: false });
  await act(async () => { release(); });
  await s.settle();
  assert.equal(s.requests.length, 1);
  assert.doesNotMatch(s.shown(), /Connected|A · macOS/, "a.test's answer is not shown under b.test");
});

test("a link can switch the settings tab while settings is open", async () => {
  const { openSettingsTab, TAB_EVENT, TAB_KEY } = await vite.ssrLoadModule("/src/shared/settingsTab.js");
  const seen = [];
  const listeners = {};
  globalThis.addEventListener = (n, f) => { listeners[n] = f; };
  globalThis.dispatchEvent = (e) => { listeners[e.type]?.(e); return true; };
  globalThis.addEventListener(TAB_EVENT, (e) => seen.push(e.detail));
  openSettingsTab("machines");
  assert.deepEqual(seen, ["machines"]);
  assert.equal(store[TAB_KEY], "machines");
  delete globalThis.addEventListener;
  delete globalThis.dispatchEvent;
});
