import React from "react";
import { NONE, currentRotation, rotationFunctions } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { actionName, slotName } from "../slotLabels.js";
import { Cap } from "./Cap.jsx";

function rotationLabel(fn, deck, t) {
  if (fn.single) return t("rotate.both", { label: t.action(fn.id, deck.actions.find((a) => a.id === fn.id)?.label ?? fn.id) });
  const up = deck.actions.find((a) => a.id === fn.right);
  return t.rotation(fn.id, up ? up.label.replace(/\s+(up|next|down|previous)$/i, "") : fn.id);
}

function rotationName(cur, deck, t) {
  if (cur.kind === "none") return null;
  return cur.kind === "fn" ? rotationLabel(cur.fn, deck, t) : t("rotate.customShort");
}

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
      <select aria-label={slotName(`knob:${k}:rotate`, t)} value={value} onChange={(e) => pick(e.target.value)}>
        <option value="none">{t("profiles.none")}</option>
        {fns.map((f) => <option key={f.id} value={f.id}>{rotationLabel(f, deck, t)}</option>)}
        {cur.kind === "custom" && (
          <option value="custom">{t("rotate.custom", { left: none(cur.left), right: none(cur.right) })}</option>
        )}
      </select>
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
  const rotName = rotationName(currentRotation(k, view, rotationFunctions(deck)), deck, t);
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
