import React from "react";
import { useDisplayTiming } from "./useDisplayTiming.js";
import { useT } from "../i18n/i18n.jsx";
import { IDENTITY, WIDE_KEY } from "../../domain/deckSlots.js";
import { screenLabel, slotName } from "./slotLabels.js";

// The completed deck screen, read only. A key without a picture, or whose picture fails or
// belongs to a newer screen (the server answers a stale rev with 409), shows its name.
// With onSelect the keys can be picked so an inspector can describe them.
export default function ScreenPreview({ screen, selected, onSelect }) {
  const t = useT();
  const timing = useDisplayTiming(screen);
  const keys = screen?.keys || [];
  const [broken, setBroken] = React.useState({});
  if (!keys.some((k) => k.icon || k.title)) return <p className="preview-empty">{t("status.noScreen")}</p>;
  return (
    <div ref={timing} className="preview-keys">
      {IDENTITY.map((i) => {
        const slot = `btn:${i}`;
        const k = keys.find((x) => x.slot === slot);
        const label = screenLabel(screen, slot);
        const src = k?.icon ? `api/deck/screen/icon/${i}.png?rev=${k.rev}` : null;
        const picture = !!src && !broken[src];
        const face = <>
          {picture && <img key={src} src={src} alt={label || slotName(slot, t)} draggable={false}
                           onError={() => setBroken((b) => ({ ...b, [src]: true }))} />}
          {!picture && label && <span className="preview-key-name" title={label}>{label}</span>}
        </>;
        const className = `preview-key${i === WIDE_KEY ? " is-wide" : ""}${picture ? "" : " is-text"}`;
        if (!onSelect) return <span key={i} className={className}>{face}</span>;
        return (
          <button key={i} type="button" className={`${className} is-pickable${selected === slot ? " is-selected" : ""}`}
                  aria-label={`${slotName(slot, t)}${label ? ` · ${label}` : ""}`} aria-pressed={selected === slot}
                  onClick={() => onSelect(slot)}>
            {face}
          </button>
        );
      })}
    </div>
  );
}
