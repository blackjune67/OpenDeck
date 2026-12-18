import React from "react";
import { NONE, currentRotation, rotationFunctions } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { Select } from "../../../shared/ui/Select.jsx";
import { actionName, rotationLabel, rotationName, slotName } from "../../../shared/deck/slotLabels.js";
import { Cap } from "./Cap.jsx";

export function RotatePicker({ k, view, deck, onChangeMany }) {
  const t = useT();
  const fns = rotationFunctions(deck);
  const cur = currentRotation(k, view, fns);
  const none = (v) => actionName(v, deck, t) ?? t("profiles.none");
  const value = cur.kind === "fn" ? cur.fn.id : cur.kind;
  const pick = (id) => {
    if (id === "custom") return; // 직접 지정 상태는 그대로 둔다 (조용히 바꾸지 않는다)
    const fn = fns.find((f) => f.id === id);
    onChangeMany({ [`knob:${k}:left`]: fn ? fn.left : NONE, [`knob:${k}:right`]: fn ? fn.right : NONE });
  };
  return (
    <span className="picker">
      <Select label={slotName(`knob:${k}:rotate`, t)} value={value} onChange={pick} options={[
        { value: "none", label: t("profiles.none") },
        ...fns.map((f) => ({ value: f.id, label: rotationLabel(f, deck, t) })),
        // Shown, never chosen over: a custom pair stays until another turn is picked.
        ...(cur.kind === "custom" ? [{ value: "custom", label: t("rotate.custom", { left: none(cur.left), right: none(cur.right) }) }] : []),
      ]} />
    </span>
  );
}

export function Knob({ k, view, deck, selected, onSelect }) {
  const t = useT();
  const rotate = `knob:${k}:rotate`;
  const rotSel = selected === rotate;
  const turn = (icon) => (
    <button type="button" className={`knob-part knob-turn${rotSel ? " is-selected" : ""}`}
            aria-label={slotName(rotate, t)} aria-pressed={rotSel} onClick={() => onSelect(rotate)}>
      <Icon name={icon} />
    </button>
  );
  const press = `knob:${k}:press`;
  const rotName = rotationName(k, view.global, deck, t);
  return (
    <div className="knob">
      <div className="knob-row">
        {turn("rotateCcw")}
        <button type="button" className={`knob-part knob-dial${selected === press ? " is-selected" : ""}`}
                aria-label={slotName(press, t)} aria-pressed={selected === press} onClick={() => onSelect(press)} />
        {turn("rotateCw")}
      </div>
      <span className="knob-name">{t("slot.knob", { n: k + 1 })}</span>
      <span className="knob-caps">
        {rotName && <span className="keycap" title={rotName}>{rotName}</span>}
        <Cap value={view.global[press]} deck={deck} />
      </span>
    </div>
  );
}
