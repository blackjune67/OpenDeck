import React from "react";
import { useT } from "../i18n/i18n.jsx";
import { IDENTITY, WIDE_KEY } from "../../domain/deckSlots.js";
import { screenLabel, slotName } from "./slotLabels.js";

export default function ScreenPreview({ screen }) {
  const t = useT();
  const keys = screen?.keys || [];
  if (!keys.some((k) => k.icon)) return <p className="preview-empty">{t("status.noScreen")}</p>;
  return (
    <div className="preview-keys">
      {IDENTITY.map((i) => {
        const k = keys.find((x) => x.slot === `btn:${i}`);
        return (
          <span key={i} className={`preview-key${i === WIDE_KEY ? " is-wide" : ""}`}>
            {k?.icon && <img key={k.rev} src={`api/deck/screen/icon/${i}.png?rev=${k.rev}`} alt={screenLabel(screen, k.slot) || slotName(k.slot, t)} draggable={false}
                             onError={(e) => { e.currentTarget.style.visibility = "hidden"; }} />}
          </span>
        );
      })}
    </div>
  );
}
