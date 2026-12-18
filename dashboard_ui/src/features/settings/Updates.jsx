import React from "react";
import { useT } from "../../shared/i18n/i18n.jsx";
import { updateBridge } from "../../shared/nativeUpdates.js";
import { Switch } from "./Field.jsx";

export default function Updates() {
  const t = useT();
  const bridge = updateBridge();
  const [status, setStatus] = React.useState(null);
  const [busy, setBusy] = React.useState(false);
  const [failed, setFailed] = React.useState(false);

  async function send(action, value) {
    setBusy(true);
    try {
      setStatus(await bridge.postMessage({ action, value: value ?? null }));
      setFailed(false);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }
  React.useEffect(() => {
    if (!bridge) return;
    const refresh = () => send("status");
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, []);

  if (!bridge || (!status && !failed)) return null;
  const toggle = (id, disabled) => (
    <div className="row">
      <label className="row-label" htmlFor={"update-" + id}>
        <span className="row-name">{t("updates." + id)}</span>
      </label>
      <span className="row-control">
        <Switch id={"update-" + id} label={t("updates." + id)} disabled={busy || disabled}
                value={!disabled && status[id]} onChange={value => send(id, value)} />
      </span>
    </div>
  );
  return (
    <section className="card group" aria-label={t("updates.title")}>
      <div className="row">
        <div className="row-label">
          <span className="row-name">{t("updates.title")} · OpenDeck {status?.version}</span>
          {status && <span className="row-help">{t(status.enabled ? "updates.help" : status.community ? "updates.community" : "updates.local")}</span>}
          {failed && <span className="error-text" role="alert">{t("updates.failed")}</span>}
        </div>
        {status?.enabled && <span className="row-control">
          <button className="btn btn-sm" type="button" disabled={busy} onClick={() => send("check")}>{t("updates.check")}</button>
        </span>}
      </div>
      {status?.enabled && toggle("checks", false)}
      {status?.enabled && toggle("downloads", !status.checks)}
    </section>
  );
}
