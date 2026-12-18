import React from "react";
import { details, effective, move, toggle } from "../../../domain/marketSettings.js";
import { validate } from "../../../domain/settingsForm.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { Select } from "../../../shared/ui/Select.jsx";
import { Switch } from "../Field.jsx";
import { controlId } from "../SettingRow.jsx";
import { Reorder } from "./Choices.jsx";
import IndicatorPicker from "./IndicatorPicker.jsx";
import SectorPicker from "./SectorPicker.jsx";
import Portfolio from "./Portfolio.jsx";

function Detail({ view, spec, value, disabled, setValue, server, names }) {
  const t = useT();
  const id = controlId(spec.path);
  const onChange = (next) => setValue(spec.path, next);
  const props = { spec, disabled, items: value, id, onChange };
  if (view === "portfolio") return <Portfolio {...props} names={names} />;
  if (view === "macro") return <IndicatorPicker {...props} />;
  if (view === "sectors") return <SectorPicker {...props} saved={server[spec.path]} enabled={server["market.enabled"] === true} />;
  // A count between the schema's bounds, sent as a number. Off (disabled) it does not open.
  return <div className="market-add">
    <span id={`${id}-label`}>{t.setting(spec.path)}</span>
    <span className="market-count">
      <Select id={id} labelledBy={`${id}-label`} disabled={disabled} value={value} onChange={(v) => onChange(Number(v))}
              options={Array.from({ length: spec.max - spec.min + 1 }, (_, i) => i + spec.min).map((n) => ({ value: n, label: t("market.count", { n }) }))} />
    </span>
  </div>;
}

export default function MarketSettings({ specs, values, server, names, draft, errors, setValue, saving, focusPath }) {
  const t = useT();
  const [open, setOpen] = React.useState({});
  const [drag, setDrag] = React.useState(null);
  React.useEffect(() => {
    if (focusPath) setOpen((current) => ({ ...current, [focusPath]: true }));
  }, [focusPath]);
  const fields = Object.fromEntries(specs.map((s) => [s.path, s]));
  const views = fields["market.views"];
  const active = effective(views, values[views.path]);
  const enabled = values["market.enabled"] === true;
  const disabled = saving || !enabled;
  const order = [...active, ...views.options.filter((id) => !active.includes(id))];
  const update = (next) => setValue(views.path, next);
  const warning = (spec) => {
    const problem = errors[spec.path] || validate(spec, values[spec.path]);
    if (!problem) return null;
    return <div className="market-feedback error-text" role="alert">{t.error(problem)}
      {!(spec.path in draft) && <span>{t("market.legacy")}</span>}
      <button type="button" className="btn btn-sm" disabled={disabled}
              onClick={() => setValue(spec.path, spec.default)}>{t("settings.resetDefault")}</button>
    </div>;
  };
  return <div className="market-settings" data-path={views.path} id={controlId(views.path)}>
    <header className="group-head">
      <h2 className="card-title">{t.setting(views.path)}{views.path in draft && <span className="dirty-dot" />}</h2>
      <span className="muted">{enabled ? t("market.active", { n: active.length }) : t("settings.off")}</span>
    </header>
    {warning(views)}
    {active.length === 1 && !disabled && <p className="market-feedback" id="last-market-view">{t("market.last")}</p>}
    {order.map((view, index) => {
      const path = details[view];
      const spec = fields[path];
      const value = spec && effective(spec, values[path]);
      const expanded = !!spec && (focusPath === path || !!open[path]);
      const label = t("market.view." + view);
      // The master switch controls what runs. Preserve the saved rotation while it is off.
      const on = enabled && index < active.length;
      const locked = disabled || !on;
      const last = on && active.length === 1;
      const summary = spec && (view === "movers" ? t("market.count", { n: value }) : value.length + "/" + spec.max);
      return <section key={view} className={"market-view" + (on ? "" : " is-off") + (drag === index ? " is-dragging" : "")}
                      onDragOver={(e) => { if (!locked && drag !== null) e.preventDefault(); }}
                      onDrop={(e) => {
                        if (locked || drag === null) return;
                        e.preventDefault();
                        update(move(active, drag, index));
                        setDrag(null);
                      }}>
        <div className="market-line">
          <span className="market-handle" aria-hidden="true" draggable={!locked}
                onDragStart={(e) => { e.dataTransfer.setData("text/plain", view); setDrag(index); }}
                onDragEnd={() => setDrag(null)}>{on && "⠿"}</span>
          {spec ? <button type="button" className="market-expand" aria-expanded={expanded} disabled={disabled}
                          aria-controls={expanded ? "detail-" + view : undefined}
                          onClick={() => setOpen({ ...open, [path]: !expanded })}>
            <Icon name="chevronRight" />{label}
            {path in draft && <span className="dirty-dot" />}
            {enabled && <span className="muted">{summary}</span>}
          </button> : <span className="market-name">{label}</span>}
          <Reorder items={active} index={index} label={label} disabled={locked} onChange={update} />
          <Switch id={"view-" + view} value={on} label={label} disabled={disabled || last}
                  describedBy={last && !disabled ? "last-market-view" : undefined}
                  onChange={() => update(toggle(active, view, views))} />
        </div>
        {spec && warning(spec)}
        {expanded && <div id={"detail-" + view} data-path={path} className="market-detail">
          <Detail {...{ view, spec, value, disabled, setValue, server, names }} />
        </div>}
      </section>;
    })}
  </div>;
}
