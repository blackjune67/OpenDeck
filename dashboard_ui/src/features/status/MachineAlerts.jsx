import React from "react";
import { Link } from "@tanstack/react-router";
import { nextAlerts } from "../../domain/machineConnection.js";
import { useLive } from "../../shared/live/live.jsx";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { openMachineSettings } from "./machineLinks.js";

// A notice when a machine that was connected drops off. It stays until the machine is back
// or the person closes it, and a machine that stays off does not raise it again.
export default function MachineAlerts() {
  const { live } = useLive();
  const t = useT();
  const [state, setState] = React.useState({ seen: {}, alerts: [] });
  const machines = live?.machines;
  React.useEffect(() => {
    if (machines) setState((s) => nextAlerts(s.seen, s.alerts, machines));
  }, [machines]);
  if (!state.alerts.length) return null;
  const close = (name) => setState((s) => ({ ...s, alerts: s.alerts.filter((a) => a.name !== name) }));
  return (
    <div className="machine-alerts" role="region" aria-label={t("machine.alerts")}>
      {state.alerts.map((a) => (
        <div key={a.name} className="notice machine-alert" role="alert">
          <Icon name="alert" />
          <span>{t("machine.dropped", { name: a.name, reason: t(`machine.reason.${a.reason || "failed"}`) })}</span>
          <Link to="/settings" className="btn btn-sm" onClick={openMachineSettings}>{t("machine.openSettings")}</Link>
          <button type="button" className="btn btn-sm btn-quiet" aria-label={t("toast.close")} onClick={() => close(a.name)}>
            <Icon name="x" />
          </button>
        </div>
      ))}
    </div>
  );
}
