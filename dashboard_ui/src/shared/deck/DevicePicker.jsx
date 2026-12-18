import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useT } from "../i18n/i18n.jsx";
import { sendJson } from "../api/client.js";
import { useToast } from "../ui/Toast.jsx";
import { Icon } from "../ui/Icon.jsx";
import { DECK_KEY } from "./queries.js";

// A top-layer popover stays below the trigger even in the scrolling narrow header.
export function DevicePicker({ live, connected }) {
  const t = useT();
  const toast = useToast();
  const qc = useQueryClient();
  const [busy, setBusy] = React.useState(false);
  const menu = React.useRef(null);
  const menuId = React.useId();
  const on = connected && !!live?.connected;
  const selected = live?.model_source === "manual" ? live.model : null;
  const label = selected || t("device.choose");
  const state = t(on ? "status.connected" : "status.disconnected");
  const disabled = busy || !connected;

  function positionMenu(event) {
    // Without anchor positioning: the menu opens 4px under the button, from its left edge.
    const { bottom, left, width } = event.currentTarget.getBoundingClientRect();
    menu.current.style.setProperty("--menu-top", `${bottom + 4}px`);
    menu.current.style.setProperty("--menu-left", `${left}px`);
    menu.current.style.setProperty("--menu-width", `${width}px`);
  }

  async function change(value) {
    menu.current?.hidePopover();
    if (disabled || value === selected) return;
    setBusy(true);
    try {
      const r = await sendJson("PUT", "api/settings", { values: { device_model: value } }, { fallbackBody: {} });
      if (!r.ok) {
        toast(t.error(r.body?.errors?.device_model || r.body?.error || String(r.status)), "error");
        return;
      }
      await Promise.all([DECK_KEY, ["settings"]].map(queryKey => qc.invalidateQueries({ queryKey })));
    } catch {
      toast(t("serverUnreachable"), "error");
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <button type="button" className={`device-pill${on ? " is-on" : ""}`} popovertarget={menuId}
              disabled={disabled} onClick={positionMenu} title={state}
              aria-label={[t.setting("device_model"), label, state].join(" · ")}>
        <span className={`lamp${on ? " is-on" : ""}`} aria-hidden="true" />
        <span className={selected ? "device-model" : undefined}>{label}</span>
        <Icon name="chevronRight" />
      </button>
      <div id={menuId} ref={menu} className="device-options" popover="auto" role="group"
           aria-label={t.setting("device_model")}>
        {["D200", "D200X"].map(id => (
          <button type="button" key={id} disabled={disabled} aria-pressed={selected === id}
                  onClick={() => change(id)}>
            {id}{selected === id && <Icon name="check" />}
          </button>
        ))}
      </div>
    </>
  );
}
