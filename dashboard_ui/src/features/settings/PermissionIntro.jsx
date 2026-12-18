import React from "react";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { useControlPermission } from "./useControlPermission.js";

// Consume the native window's one-time hint before the hash router starts.
// A reload, a second window or a browser visiting the dashboard must not replay it.
export function takeFirstLaunch(view) {
  if (!view.webkit?.messageHandlers) return false;
  const url = new URL(view.location.href);
  if (url.searchParams.get("firstLaunch") !== "1") return false;
  url.searchParams.delete("firstLaunch");
  view.history.replaceState(view.history.state, "", url);
  return true;
}

export function PermissionIntro() {
  const [closed, close] = React.useReducer(() => true, false);
  return closed ? null : <IntroDialog close={close} />;
}

function IntroDialog({ close }) {
  const t = useT();
  const ref = React.useRef(null);
  const { data, status, busy, failed, acted, act, refetch } = useControlPermission();
  const granted = status === "granted";
  const skip = !acted && (granted || status === "error" || data?.packaged === false);
  React.useEffect(() => {
    if (skip) close();
    else if (status !== "checking" && !ref.current?.open) ref.current?.showModal();
  }, [skip, status, close]);

  if (skip || status === "checking") return null;
  const action = status === "error" ? "retry" : acted ? "permission.settings" : "permission.request";
  return (
    <dialog className="dialog permission-intro" ref={ref} aria-labelledby="permission-title" onCancel={close}>
      <h3 id="permission-title">
        <Icon name={granted ? "checkCircle" : "sliders"} />
        {t(granted ? "permission.intro.allowed" : "permission.intro.title")}
      </h3>
      {!granted && <>
        <p>{t("permission.intro.body")}</p>
        <p role="status">{acted
          ? t("permission.guide", { pane: t("permission." + data.pane), app: "OpenDeck" })
          : t("permission.intro.hint")}</p>
        {failed && <p className="error-text" role="alert">{t("permission.failed")}</p>}
      </>}
      <div className="dialog-buttons">
        <button type="button" className="btn" onClick={close}>
          {t(granted ? "permission.intro.done" : "permission.intro.later")}
        </button>
        {!granted && <button type="button" className="btn btn-primary" disabled={busy}
          onClick={() => status === "error" ? refetch() : act(acted ? "settings" : "request")}>{t(action)}</button>}
      </div>
    </dialog>
  );
}
