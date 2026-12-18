import React from "react";
import { NONE, split } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { slotName } from "../../../shared/deck/slotLabels.js";

// layout: the value is a home-layout slot (format 2): "" leaves the slot empty and there is no
// "key off" (an empty slot already does nothing).
export function ActionPicker({ slot, value, deck, onChange, disabled, layout = false, label }) {
  const t = useT();
  const rotation = slot.endsWith(":left") || slot.endsWith(":right");
  const [base, arg] = split(value?.type === "app" ? "app" : value);
  const specs = deck.actions.filter((a) => !rotation || a.directional);
  const options = value?.type === "app" ? [{ id: "app", label: value.name }] : [];
  for (const a of specs) {
    if (a.id === "profile") {
      // 프로필 하나로 바로 가는 예전 지정(profile:ID)은 새로 고를 수 없다. 이미 지정된 칸에서만 그 값을 보여 준다.
      if (base === "profile") {
        const name = deck.profiles.items.find((p) => p.id === arg)?.name ?? arg;
        options.push({ id: value, label: t("action.profileLegacy", { name }) });
      }
    } else if (a.id === NONE && layout) {
      options.push({ id: "", label: t("home.emptyOption") });
    } else if (a.id === NONE && slot.startsWith("btn:")) {
      // 키의 none 은 "아래 홈 칸 대신 아무것도 하지 않음"이다. 비우기(페이지 기본 동작)와 헷갈리지 않게 이름을 따로 둔다.
      options.push({ id: "", label: t("profiles.pageDefault") }, { id: a.id, label: t("action.keyOff") });
    } else if (a.id === NONE) {
      options.push({ id: a.id, label: t("profiles.none") }); // 물리 버튼·노브: 지정 안 함
    } else options.push({ id: a.prefix ? a.id + ":" : a.id, label: t.action(a.id, a.label) });
  }
  const current = base === "profile" ? value : specs.find((a) => a.id === base)?.prefix ? base + ":" : base;
  const spec = deck.actions.find((a) => a.id === base);
  return (
    <span className="picker">
      <select
        aria-label={label ?? slot}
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
