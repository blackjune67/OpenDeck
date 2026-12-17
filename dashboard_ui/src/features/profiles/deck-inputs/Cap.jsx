import React from "react";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { actionName } from "../../../shared/deck/slotLabels.js";

export function Cap({ value, deck }) {
  const t = useT();
  const name = actionName(value, deck, t);
  return name ? <span className="keycap" title={name}>{name}</span> : null;
}
