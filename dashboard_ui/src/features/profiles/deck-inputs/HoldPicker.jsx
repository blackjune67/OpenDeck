import React from "react";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { ActionPicker } from "./ActionPicker.jsx";

// Holds use the same catalog as taps. No app picker or physical/rotation slots.
export default function HoldPicker({ slot, value, deck, onChange, defaultLabel }) {
  const t = useT();
  return (
    <div className="home-field press-hold">
      <span className="field-label">{t("press.hold")} <span className="hold-time">{t("press.time")}</span></span>
      <ActionPicker slot={slot} deck={deck} layout label={t("press.hold")} value={value || ""}
                    emptyLabel={defaultLabel ?? t("profiles.none")} onChange={onChange} />
    </div>
  );
}
