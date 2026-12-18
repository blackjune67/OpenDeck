import React from "react";
import { NONE, split } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { slotName } from "../../../shared/deck/slotLabels.js";

// layout: the value is a home-layout slot (format 2): "" leaves the slot empty and there is no
// "key off" (an empty slot already does nothing).
export function ActionPicker({ slot, value, deck, onChange, disabled, layout = false, label, emptyLabel, homeOptions = [] }) {
  const t = useT();
  const rotation = slot.endsWith(":left") || slot.endsWith(":right");
  const retired = typeof value === "string" && value.startsWith("profile:");
  const [base, arg] = split(retired ? NONE : value?.type === "app" ? "app" : value);
  const specs = deck.actions.filter((a) => a.id !== "profile" && (!rotation || a.directional));
  const options = value?.type === "app" ? [{ id: "app", label: value.name }] : [];
  for (const a of specs) {
    if (a.id === NONE && layout) {
      options.push({ id: "", label: emptyLabel ?? t("home.emptyOption") },
        ...homeOptions.map(id => ({ id, label: t("home." + id) })));
    } else if (a.id === NONE && slot.startsWith("btn:")) {
      // 키의 none 은 "아래 홈 칸 대신 아무것도 하지 않음"이다. 비우기(페이지 기본 동작)와 헷갈리지 않게 이름을 따로 둔다.
      options.push({ id: "", label: t("profiles.pageDefault") }, { id: a.id, label: t("action.keyOff") });
    } else if (a.id === NONE) {
      options.push({ id: a.id, label: t("profiles.none") }); // 물리 버튼·노브: 지정 안 함
    } else if (!homeOptions.includes(a.id)) options.push({ id: a.prefix ? a.id + ":" : a.id, label: t.action(a.id, a.label) });
  }
  const spec = specs.find((a) => a.id === base);
  const current = spec?.prefix ? base + ":" : base;
  return (
    <span className="picker">
      <select
        aria-label={label ?? slot}
        disabled={disabled}
        value={(layout || slot.startsWith("btn:")) && (!value || retired) ? "" : current}
        onChange={(e) => onChange(e.target.value.endsWith(":") ? e.target.value + (arg || "1") : e.target.value)}
      >
        {options.map((o) => (
          <option key={o.id} value={o.id}>{o.label}</option>
        ))}
      </select>
      {spec?.prefix && (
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
