import React from "react";
import { NONE, split } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { slotName } from "../../../shared/deck/slotLabels.js";

export function ActionPicker({ slot, value, deck, onChange, disabled }) {
  const t = useT();
  const rotation = slot.endsWith(":left") || slot.endsWith(":right");
  const [base, arg] = split(value?.type === "app" ? "app" : value);
  const specs = deck.actions.filter((a) => !rotation || a.directional);
  const profileOptions = deck.profiles.items.map((p) => ({ id: `profile:${p.id}`, label: t("action.profileOption", { name: p.name }) }));
  const options = value?.type === "app" ? [{ id: "app", label: value.name }] : [];
  for (const a of specs) {
    if (a.id === "profile") {
      if (!rotation) options.push(...profileOptions);
    } else if (a.id === NONE && slot.startsWith("btn:")) {
      options.push({ id: "", label: t("profiles.pageDefault") }, { id: a.id, label: t.action(a.id, a.label) });
    } else options.push({ id: a.prefix ? a.id + ":" : a.id, label: t.action(a.id, a.label) });
  }
  const current = base === "profile" ? value : specs.find((a) => a.id === base)?.prefix ? base + ":" : base;
  const spec = deck.actions.find((a) => a.id === base);
  return (
    <span className="picker">
      <select
        aria-label={slot}
        disabled={disabled}
        value={slot.startsWith("btn:") && !value ? "" : current}
        onChange={(e) => onChange(e.target.value.endsWith(":") && e.target.value !== "profile:" ? e.target.value + (arg || "1") : e.target.value)}
      >
        {options.map((o) => (
          <option key={o.id} value={o.id}>{o.label}</option>
        ))}
      </select>
      {spec?.prefix && base !== "profile" && (
        <input
          type="number"
          min={1}
          aria-label={t("profiles.number", { slot: slotName(slot, t) })}
          disabled={disabled}
          value={arg}
          onChange={(e) => onChange(`${base}:${e.target.value}`)}
        />
      )}
    </span>
  );
}
