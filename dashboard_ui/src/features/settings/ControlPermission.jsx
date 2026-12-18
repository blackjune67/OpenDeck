import React from "react";
import { useT } from "../../shared/i18n/i18n.jsx";
import { useControlPermission } from "./useControlPermission.js";

export default function ControlPermission() {
  const t = useT();
  const { data, status, busy, failed, acted, refetch, act } = useControlPermission();
  return (
    <div className="row">
      <div className="row-label">
        <div className="row-name-line">
          <span className="row-name">{t("permission.title")}</span>
          <span className="row-note" role="status">{t("permission." + status)}</span>
        </div>
        <span className="row-help">{t("permission.help")}</span>
        {acted && status === "missing" && (
          <span className="row-help">{t("permission.guide", {
            pane: t("permission." + data.pane), app: data.packaged ? "OpenDeck" : t("permission.terminal"),
          })}</span>
        )}
        {failed && <span className="error-text" role="alert">{t("permission.failed")}</span>}
      </div>
      <div className="permission-actions">
        {status === "error" && <button type="button" className="btn btn-sm" onClick={() => refetch()}>{t("retry")}</button>}
        {status === "missing" && <button type="button" className="btn btn-sm btn-primary" disabled={busy}
          onClick={() => act("request")}>{t("permission.request")}</button>}
        <button type="button" className="btn btn-sm" disabled={busy}
          onClick={() => act("settings")}>{t("permission.settings")}</button>
      </div>
    </div>
  );
}
