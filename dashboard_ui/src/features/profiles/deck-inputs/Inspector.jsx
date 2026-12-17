import React from "react";
import { IDENTITY, WIDE_KEY } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import AppPicker, { useMissingApps } from "../app-picker/AppPicker.jsx";
import { actionName, screenLabel, slotName } from "../../../shared/deck/slotLabels.js";
import { ActionPicker } from "./ActionPicker.jsx";
import { RotatePicker } from "./Knob.jsx";

export default function Inspector({ selected, view, deck, onChange, onChangeMany, onSelect, screen, onSwap, canDrop }) {
  const t = useT();
  const [kind, idx] = selected.split(":");
  const shared = kind === "phys" || kind === "knob";
  const slots = kind === "knob" ? [`knob:${idx}:rotate`, `knob:${idx}:press`] : [selected];
  const title = kind === "knob" ? t("slot.knob", { n: Number(idx) + 1 }) : slotName(selected, t);
  const app = view.assignments[selected]?.type === "app" ? view.assignments[selected] : null;
  const missing = useMissingApps([app]);
  const valueOf = (slot) => (shared ? view.global[slot] : view.assignments[slot]);
  return (
    <aside className="card inspector" aria-label={t("profiles.selectedInput")}>
      <div className="inspector-head">
        <h2 className="inspector-title">{title}</h2>
        <span className="inspector-scope">{t("profiles.scopeProfile")}</span>
      </div>
      {slots.map((slot) => (
        <div key={slot} className={`assign${slots.length > 1 && slot === selected ? " is-selected" : ""}`}>
          {slots.length > 1 && (
            <button type="button" className="assign-label" onClick={() => onSelect(slot)}>
              {t(`partTitle.${slot.split(":")[2]}`)}
            </button>
          )}
          {slot.endsWith(":rotate")
            ? <>
                <RotatePicker k={Number(idx)} view={view} deck={deck} onChangeMany={onChangeMany} />
                <span className="rotate-hint">{t("rotate.hint")}</span>
              </>
            : <ActionPicker slot={slot} value={valueOf(slot)} deck={deck} onChange={(v) => onChange(slot, v)} />}
        </div>
      ))}
      {kind === "btn" && Number(idx) < WIDE_KEY && <div>
        {missing.includes(app?.path) && <span className="error-text">{t("apps.missing")}</span>}
        <AppPicker key={selected} app={app} pages={view.assignments} onPick={v => onChange(selected, v)} />
      </div>}
      {kind === "btn" && IDENTITY.some((j) => canDrop(Number(idx), j)) && (
        <label className="swap">
          <span>{t("profiles.swapWith")}</span>
          <span className="picker">
            <select value="" onChange={(e) => e.target.value !== "" && onSwap(Number(idx), Number(e.target.value))}>
              <option value="">—</option>
              {IDENTITY.filter((j) => canDrop(Number(idx), j)).map((j) => (
                <option key={j} value={j}>{slotName(`btn:${j}`, t)}</option>
              ))}
            </select>
          </span>
        </label>
      )}
      {kind === "btn" && !actionName(valueOf(selected), deck, t) && (
        <div className="page-default">
          <p>
            {t("profiles.pageDefault")}
            {screen?.page != null && (screenLabel(screen, selected)
              ? <> · {t("profiles.nowShowing", { label: screenLabel(screen, selected), page: screen.page_name || screen.page })}</>
              : <> · {t("profiles.onPage", { page: screen.page_name || screen.page })}</>)}
          </p>
          <p className="muted">{t("profiles.pageDefaultNote")}</p>
        </div>
      )}
    </aside>
  );
}
