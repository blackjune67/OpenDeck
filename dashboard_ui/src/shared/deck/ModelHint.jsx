import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useT } from "../i18n/i18n.jsx";
import { sendJson } from "../api/client.js";

// 모델 자동 감지가 실패했을 때 솔직하게 알리고, 설정(device_model)을 한 번에 바꾸게 한다. 추측은 하지 않는다.
export function ModelHint({ model, source }) {
  const t = useT();
  const qc = useQueryClient();
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  if (source !== "default" && source !== "manual") return null;
  const setModel = async (value) => {
    setBusy(true);
    setError("");
    try {
      const r = await sendJson("PUT", "api/settings", { values: { device_model: value } }, { fallbackBody: {} });
      if (!r.ok) {
        const body = r.body;
        setError(t.error(body.errors?.device_model || body.error || String(r.status)));
      }
    } catch (e) {
      setError(t("serverUnreachable"));
    }
    setBusy(false);
    qc.invalidateQueries({ queryKey: ["deck"] });
    qc.invalidateQueries({ queryKey: ["settings"] });
  };
  return (
    <span className="model-hint">
      {source === "default"
        ? <>{t("model.notDetected", { model })}<button type="button" className="btn btn-sm" disabled={busy} onClick={() => setModel("D200X")}>{t("model.isD200X")}</button></>
        : <>{t("model.manual", { model })}<button type="button" className="btn btn-sm btn-quiet" disabled={busy} onClick={() => setModel(null)}>{t("model.useAuto")}</button></>}
      {error && <span className="error-text">{error}</span>}
    </span>
  );
}
