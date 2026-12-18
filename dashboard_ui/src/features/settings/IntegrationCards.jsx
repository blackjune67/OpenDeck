import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { META } from "../../domain/settingsForm.js";
import { readJson, requestJson } from "../../shared/api/client.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { Switch } from "./Field.jsx";

function ConnectionRow({ name, status, active, action, disabled, onOpen, onConfirm, confirmBody, retry, error, note, children }) {
  const t = useT();
  const statusId = React.useId();
  const [confirm, setConfirm] = React.useState(null);
  const [pending, setPending] = React.useState(false);
  const [failed, setFailed] = React.useState(false);
  const change = async () => {
    setConfirm(null);
    setPending(true);
    setFailed(false);
    try {
      await onConfirm(confirm);
    } catch {
      setFailed(true);
    } finally {
      setPending(false);
    }
  };
  return (
    <div className="usage-row" role="group" aria-label={name}>
      <div className="usage-service">
        <h3 className="row-name">{name}</h3>
        <span className="usage-state" role="status" id={statusId}>
          <span className={`lamp${active ? " is-on" : ""}`} aria-hidden="true" />
          {status}
        </span>
      </div>
      {children}
      <div className="usage-action">
        <Switch label={name} describedBy={statusId} value={action === "disconnect"}
                disabled={!action || pending || disabled || !!retry}
                onChange={() => { onOpen?.(); setConfirm(action); }} />
      </div>
      {failed || error ? <p role="alert" className="error-text">
        {error || t("usage.saveError", { name })}
        {retry && <button type="button" className="btn btn-sm" onClick={retry}>{t("retry")}</button>}
      </p>
        : note && <p className="usage-note">{note}</p>}
      {confirm && (
        <ConfirmDialog title={t("usage.confirm", { name, action: t("usage." + confirm) })}
                       danger={confirm === "disconnect"} buttons={[
          { label: t("usage." + confirm), onClick: change, disabled: disabled || confirm !== action },
          { label: t("dialog.cancel"), onClick: () => setConfirm(null) },
        ]}>
          <p>{confirmBody(confirm)}</p>
        </ConfirmDialog>
      )}
    </div>
  );
}

const serviceNames = { claude: "Claude Code", codex: "Codex", agy: "Agy" };

function UsageRow({ provider, enabled, saving, onChange, host = "" }) {
  const t = useT();
  const client = useQueryClient();
  const claude = provider === "claude";
  const agy = provider === "agy";
  const [target, setTarget] = React.useState("");
  const name = serviceNames[provider];
  const key = [provider + "-usage", enabled, host];
  const url = "api/" + provider;
  const query = useQuery({
    queryKey: key, queryFn: () => readJson(url), enabled,
    refetchInterval: claude ? 5000 : 30000, retry: false, gcTime: 0,
  });
  const data = enabled ? query.data : null;
  const state = !enabled ? "off" : query.isError ? "error" : data?.state || "loading";
  const linked = ["linked", "live", "log", "manual", "waiting", "stale"].includes(state);
  const status = linked ? "linked" : ["off", "loading"].includes(state) ? state : "attention";
  const note = ["manual", "missing", "moved", "detached", "conflict", "log", "login", "unavailable"].includes(state)
    ? provider + "." + state
    : state === "stale" || data?.stale ? "usage.stale"
    : state === "waiting" || (linked && !data.checked) ? "usage.waiting"
    : agy && linked ? "agy.source" : null;
  // Codex and Agy can be enabled even while waiting for login or usage data.
  const action = !claude ? (enabled ? "disconnect" : "connect")
    : state === "off" ? "connect"
    : linked || ["moved", "detached"].includes(state) ? "disconnect" : null;
  const remaining = (value) => typeof value === "number" ? Math.round(100 - value) + "%" : t("usage.unavailable");
  const change = async (action) => {
    if (!claude) {
      const values = { [provider + ".enabled"]: action === "connect" };
      if (agy && action === "connect") values["agy.host"] = target.trim();
      return onChange(values);
    }
    const result = await requestJson(url, { method: "PUT", body: { action } });
    await client.cancelQueries({ queryKey: key });
    client.setQueryData(key, result);
  };
  const source = host && host !== "local" ? host : t("agy.local");
  const confirmBody = (a) => agy && a === "connect" ? (
    <>
      {t("agy.connectBody")}
      <label className="agy-host">{t("agy.host")}
        <input className="control" value={target} placeholder={t("agy.local")} autoComplete="off"
               onChange={(e) => setTarget(e.target.value)} />
      </label>
    </>
  ) : t(provider + "." + a + "Body");
  return (
    <ConnectionRow name={name} active={linked} status={t("usage." + status)} action={action}
                   disabled={saving || state === "manual"} onConfirm={change}
                   onOpen={agy ? () => setTarget(["studio-host", "local"].includes(host) ? "" : host) : undefined}
                   confirmBody={confirmBody}
                   retry={state === "error" && (() => query.refetch())}
                   error={state === "error" && t(provider + ".error")} note={note && t(note, { name, source })}>
      <dl className="usage-details">
        <div><dt>{t("usage.five")}</dt><dd>{remaining(data?.five)}</dd></div>
        <div><dt>{t("usage.week")}</dt><dd>{remaining(data?.week)}</dd></div>
        <div><dt>{t("usage.updated")}</dt><dd>{data?.checked
          ? new Date(data.checked * 1000).toLocaleString(t.lang, { dateStyle: "short", timeStyle: "short" })
          : "—"}</dd></div>
      </dl>
    </ConnectionRow>
  );
}

// These preferences have no usage endpoint. Show the saved choice and its actual effect.
function PreferenceRow({ path, enabled, saving, onChange }) {
  const t = useT();
  const name = t.setting(path);
  const help = t.help(path);
  return (
    <ConnectionRow name={name} active={enabled} status={t(enabled ? "usage.enabled" : "usage.disabled")}
                   action={enabled ? "disconnect" : "connect"} disabled={saving}
                   onConfirm={(a) => onChange({ [path]: a === "connect" })}
                   confirmBody={(a) => t("usage." + a + "Setting", { name, help })}>
      <p className="usage-help">{help}</p>
    </ConnectionRow>
  );
}

export default function IntegrationCards({ claude, specs, values, saving, onChange }) {
  const t = useT();
  const usage = specs.filter((s) => META[s.path].connection === "usage");
  const parcels = specs.find((s) => META[s.path].connection === "parcels");
  const row = ({ path }) => path === "codex.enabled" || path === "agy.enabled"
    ? <UsageRow key={path} provider={path.split(".")[0]} enabled={values[path]} saving={saving}
                host={path === "agy.enabled" ? values["agy.host"] : undefined} onChange={onChange} />
    : <PreferenceRow key={path} path={path} enabled={values[path]} saving={saving} onChange={onChange} />;
  return (
    <>
      {(claude || usage.length > 0) && (
        <section className="card group integration-card usage-card" aria-label={t("usage.title")}>
          <header className="group-head">
            <h2 className="card-title"><Icon name="activity" />{t("usage.title")}</h2>
            <p className="group-desc">{t("usage.hint")}</p>
          </header>
          {claude && <UsageRow provider="claude" enabled saving={saving} />}
          {usage.map(row)}
        </section>
      )}
      {parcels && <section className="card group integration-card">{row(parcels)}</section>}
    </>
  );
}
