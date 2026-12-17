import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { readJson, requestJson } from "../../shared/api/client.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";

const services = {
  claude: { name: "Claude Code", interval: 5000 },
  codex: { name: "Codex", interval: 30000 },
};

function UsageRow({ provider, enabled, saving, onCodexChange }) {
  const t = useT();
  const client = useQueryClient();
  const { name, interval } = services[provider];
  const key = [provider + "-usage", enabled];
  const url = "api/" + provider;
  const query = useQuery({
    queryKey: key, queryFn: () => readJson(url), enabled,
    refetchInterval: interval, retry: false, gcTime: 0,
  });
  const [confirm, setConfirm] = React.useState(null);
  const [pending, setPending] = React.useState(false);
  const [failed, setFailed] = React.useState(false);
  const data = enabled ? query.data : null;
  const state = !enabled ? "off" : query.isError ? "error" : data?.state || "loading";
  const linked = ["linked", "live", "log", "manual", "waiting", "stale"].includes(state);
  const status = linked ? "linked" : ["off", "loading"].includes(state) ? state : "attention";
  const note = ["manual", "missing", "moved", "detached", "conflict", "log"].includes(state)
    ? provider + "." + state
    : state === "stale" || data?.stale ? "usage.stale"
    : state === "waiting" || (linked && !data.checked) ? "usage.waiting" : null;
  const action = state === "off" ? "connect"
    : provider === "codex" || linked || ["moved", "detached"].includes(state) ? "disconnect" : null;
  const error = failed || state === "error";
  const remaining = (value) => typeof value === "number" ? Math.round(100 - value) + "%" : t("usage.unavailable");
  const change = async () => {
    setConfirm(null);
    setPending(true);
    setFailed(false);
    try {
      if (provider === "codex") {
        await onCodexChange(confirm === "connect");
      } else {
        const result = await requestJson(url, { method: "PUT", body: { action: confirm } });
        await client.cancelQueries({ queryKey: key });
        client.setQueryData(key, result);
      }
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
        <span className="usage-state" role="status">
          <span className={`lamp${linked ? " is-on" : ""}`} aria-hidden="true" />
          {t("usage." + status)}
        </span>
      </div>
      <dl className="usage-details">
        <div><dt>{t("usage.five")}</dt><dd>{remaining(data?.five)}</dd></div>
        <div><dt>{t("usage.week")}</dt><dd>{remaining(data?.week)}</dd></div>
        <div><dt>{t("usage.updated")}</dt><dd>{data?.checked
          ? new Date(data.checked * 1000).toLocaleString(t.lang, { dateStyle: "short", timeStyle: "short" })
          : "—"}</dd></div>
      </dl>
      <div className="usage-action">
        {state === "error" ? (
          <button type="button" className="btn btn-sm" onClick={() => query.refetch()}>{t("retry")}</button>
        ) : (
          <button type="button" className="btn btn-sm" disabled={!action || state === "manual" || pending || saving}
                  onClick={() => setConfirm(action)}>{t("usage." + (action || "connect"))}</button>
        )}
      </div>
      {error ? <p role="alert" className="error-text">{t(provider + ".error")}</p>
        : note && <p className="usage-note">{t(note, { name })}</p>}
      {confirm && (
        <ConfirmDialog title={t("usage.confirm", { name, action: t("usage." + confirm) })}
                       danger={confirm === "disconnect"} buttons={[
          { label: t("usage." + confirm), onClick: change },
          { label: t("dialog.cancel"), onClick: () => setConfirm(null) },
        ]}>
          <p>{t(provider + "." + confirm + "Body")}</p>
        </ConfirmDialog>
      )}
    </div>
  );
}

export default function UsageCard({ claude, codex, codexEnabled, saving, onCodexChange }) {
  const t = useT();
  if (!claude && !codex) return null;
  return (
    <section className="card group usage-card" aria-label={t("usage.title")}>
      <header className="group-head">
        <h2 className="card-title"><Icon name="activity" />{t("usage.title")}</h2>
        <p className="group-desc">{t("usage.hint")}</p>
      </header>
      {claude && <UsageRow provider="claude" enabled saving={saving} />}
      {codex && <UsageRow provider="codex" enabled={codexEnabled} saving={saving} onCodexChange={onCodexChange} />}
    </section>
  );
}
