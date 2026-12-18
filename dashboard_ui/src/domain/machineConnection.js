// Machine SSH connection rules, kept apart from React: what a check result asks the person
// to do next, and which disconnect notices to raise or clear as live machine states arrive.

// The next step a failed check or key install offers.
//   trust:   an unknown host; show its fingerprint and offer to trust it
//   install: the key is missing; offer the one-time password install
//   copyKey: the Mac refuses password logins; show the public key to add by hand
export function nextStep(result) {
  if (!result || result.ok) return null;
  if (result.reason === "host_unknown" && result.fingerprint) return "trust";
  if (result.reason === "key_needed" || result.reason === "wrong_password") return "install";
  if (result.reason === "password_disabled" && result.public_key) return "copyKey";
  return null;
}

// Whether a row has an address worth checking (a local machine has none).
export const hasAddress = (ssh) => typeof ssh === "string" && ssh.trim() !== "" && ssh.trim() !== "local";

// Disconnect notices from one live update to the next. `seen` maps a machine name to its
// last known state; `alerts` are the notices showing now ({ name, reason }).
// A notice is raised only when a machine that was online goes offline, so a machine that
// stays off (or was never on) never repeats it; it is cleared when the machine is back
// online or no longer configured. Returns the next { seen, alerts }.
export function nextAlerts(seen, alerts, machines) {
  const list = Array.isArray(machines) ? machines : [];
  const names = new Set(list.map((m) => m.name));
  let next = alerts.filter((a) => names.has(a.name));
  const now = {};
  for (const m of list) {
    // "unknown" comes between probes (after a settings change): keep the last real state.
    now[m.name] = m.state === "unknown" ? (seen[m.name] ?? "unknown") : m.state;
    if (m.state === "online") next = next.filter((a) => a.name !== m.name);
    else if (m.state === "offline" && seen[m.name] === "online" && !next.some((a) => a.name === m.name))
      next = [...next, { name: m.name, reason: m.reason ?? null }];
  }
  return { seen: now, alerts: next };
}
