import React from "react";
import { move, toggle } from "../../../domain/marketSettings.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";

export function Reorder({ items, index, label, disabled, onChange }) {
  const t = useT();
  return <span className="market-order">
    {[-1, 1].map((step) => (
      <button type="button" key={step} className="market-icon" disabled={disabled || index + step < 0 || index + step >= items.length}
              aria-label={t(step < 0 ? "market.up" : "market.down", { name: label })}
              onClick={() => onChange(move(items, index, index + step))}>
        <Icon name="arrowUp" />
      </button>
    ))}
  </span>;
}

export function Selection({ spec, items, disabled, onChange, label = String }) {
  const t = useT();
  return <>
    <div className="market-chips">
      {items.map((item, index) => (
        <span key={JSON.stringify([item, items.indexOf(item) === index ? null : index])} className="market-chip">
          <span>{label(item)}</span>
          <Reorder {...{ items, index, disabled, onChange }} label={label(item)} />
          <button type="button" className="market-icon" disabled={disabled || items.length <= (spec.min || 0)}
                  aria-label={t("market.remove", { name: label(item) })}
                  onClick={() => onChange(items.filter((_, i) => i !== index))}><Icon name="x" /></button>
        </span>
      ))}
    </div>
    {items.length === spec.max && !disabled && <span className="market-cap">{t("market.full", { n: spec.max })}</span>}
    <button type="button" className="btn btn-sm btn-quiet market-reset" disabled={disabled}
            onClick={() => onChange(spec.default)}><Icon name="rotateCcw" />{t("settings.resetDefault")}</button>
  </>;
}

export function Choice({ id, spec, items, disabled, onChange, children }) {
  const selected = items.includes(id);
  const locked = selected ? items.length <= (spec.min || 0) : items.length >= spec.max;
  return <label>
    <input type="checkbox" checked={selected} disabled={disabled || locked}
           onChange={() => onChange(toggle(items, id, spec))} />
    <span>{children}</span>
  </label>;
}
