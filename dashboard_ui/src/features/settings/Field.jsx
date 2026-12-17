import React from "react";
import { addChip, splitChips } from "../../domain/settingsForm.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";

// One control per setting type. `id` names the control so its label, help and error can
// point at it; `describedBy` lists those ids. Every control takes `disabled`.

function Switch({ id, value, onChange, disabled, describedBy, label }) {
  const t = useT();
  return (
    <span className="switch-wrap">
      <input id={id} className="switch" type="checkbox" role="switch" checked={!!value} disabled={disabled}
             aria-describedby={describedBy} aria-label={label} onChange={(e) => onChange(e.target.checked)} />
      <span className="switch-text" aria-hidden="true">{t(value ? "settings.on" : "settings.off")}</span>
    </span>
  );
}

// A number input that keeps what was typed while it is not yet a number, so "-" or ""
// can be fixed in place; the draft gets "" for empty and a number otherwise.
function NumberField({ id, spec, value, onChange, disabled, describedBy, invalid, unit, label }) {
  const t = useT();
  return (
    <span className="number-field">
      <input id={id} className="control" type="number" inputMode={spec.type === "int" ? "numeric" : "decimal"}
             step={spec.type === "int" ? 1 : "any"} min={spec.min} max={spec.max}
             value={value ?? ""} disabled={disabled} aria-invalid={invalid || undefined} aria-describedby={describedBy}
             aria-label={label}
             onChange={(e) => onChange(e.target.value === "" ? "" : Number(e.target.value))} />
      {unit && <span className="unit">{t(`settings.unit.${unit}`)}</span>}
    </span>
  );
}

function EnumSelect({ id, spec, value, onChange, disabled, describedBy, label }) {
  const t = useT();
  const kind = spec.type;
  return (
    <select id={id} className="control" value={value ?? ""} disabled={disabled} aria-describedby={describedBy} aria-label={label}
            onChange={(e) => {
              const v = e.target.value;
              onChange(v === "" ? null : kind === "enum_int" ? Number(v) : v);
            }}>
      {kind === "enum_null" && <option value="">{t("settings.autoDetect")}</option>}
      {spec.options.map((o) => <option key={o} value={o}>{t.option(spec.path, o)}</option>)}
    </select>
  );
}

// A row of buttons for a short list of choices (radio semantics, arrow keys move).
function Segmented({ id, spec, value, onChange, disabled, describedBy, label }) {
  const t = useT();
  const opts = spec.options;
  const move = (e, i) => {
    const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = opts[(i + step + opts.length) % opts.length];
    onChange(next);
    e.currentTarget.parentElement?.querySelector(`[data-value="${next}"]`)?.focus();
  };
  return (
    <span id={id} className="segmented" role="radiogroup" aria-label={label} aria-describedby={describedBy}>
      {opts.map((o, i) => (
        <button key={o} type="button" role="radio" data-value={o} aria-checked={value === o} disabled={disabled}
                tabIndex={value === o || (!opts.includes(value) && i === 0) ? 0 : -1}
                className={value === o ? "is-selected" : ""} onClick={() => onChange(o)} onKeyDown={(e) => move(e, i)}>
          {t.option(spec.path, o)}
        </button>
      ))}
    </span>
  );
}

// 0–1 stored, 0–100 % shown.
function Percent({ id, value, onChange, disabled, describedBy, label }) {
  const pct = Math.round((typeof value === "number" ? value : 0) * 100);
  return (
    <span className="percent">
      <input id={id} type="range" min={0} max={100} step={5} value={pct} disabled={disabled}
             aria-describedby={describedBy} aria-label={label} aria-valuetext={`${pct}%`}
             onChange={(e) => onChange(Number(e.target.value) / 100)} />
      <output htmlFor={id} className="percent-value">{pct}%</output>
    </span>
  );
}

// Text items as chips. Enter or a comma adds, × or Backspace in the empty box removes.
// `local` lets null mean "this Mac" (hooks.hosts); null and "" are kept as they are.
function ChipInput({ id, value, onChange, disabled, describedBy, local, label }) {
  const t = useT();
  const list = Array.isArray(value) ? value : [];
  const [text, setText] = React.useState("");
  const commit = () => {
    const next = addChip(list, text);
    if (next !== list) onChange(next);
    setText("");
  };
  const name = (x) => (x === null ? t("settings.thisMac") : x === "" ? t("settings.emptyText") : x);
  return (
    <span className={`chips${disabled ? " is-disabled" : ""}`}>
      <span className="chip-list">
        {list.map((x, i) => (
          <span key={`${i}:${x}`} className={`chip-item${x === null ? " is-local" : ""}`}>
            {x === null && <Icon name="home" />}
            <span>{name(x)}</span>
            <button type="button" disabled={disabled} aria-label={t("settings.chipRemove", { item: name(x) })}
                    onClick={() => onChange(list.filter((_, j) => j !== i))}><Icon name="x" /></button>
          </span>
        ))}
        <input id={id} className="chip-text" type="text" value={text} disabled={disabled}
               placeholder={t("settings.chipAdd")} aria-describedby={describedBy} aria-label={label}
               onChange={(e) => {
                 const v = e.target.value;
                 if (!v.includes(",")) return setText(v);
                 const r = splitChips(list, v);
                 if (r.list !== list) onChange(r.list);
                 setText(r.rest);
               }}
               onBlur={commit}
               onKeyDown={(e) => {
                 if (e.key === "Enter") { e.preventDefault(); commit(); }
                 else if (e.key === "Backspace" && text === "" && list.length) onChange(list.slice(0, -1));
               }} />
      </span>
      {local && !list.includes(null) && (
        <button type="button" className="btn btn-sm btn-quiet" disabled={disabled} onClick={() => onChange([...list, null])}>
          <Icon name="plus" />{t("settings.addThisMac")}
        </button>
      )}
    </span>
  );
}

const PLACEHOLDER = { "machines.ssh": "user@host", "machines.name": "MacBook", "external_drives.volume": "My Book", "external_drives.machine": "Studio" };
const emptyRow = (fields) => Object.fromEntries(fields.map((f) => [f.path, f.type === "bool" ? false : f.type === "nullable_string" ? null : ""]));

// Rows of small forms (machines, external drives). Removing a row only changes the draft;
// the last removal can be undone in place until the list is saved or discarded.
function ObjectList({ id, spec, value, onChange, disabled, dirty }) {
  const t = useT();
  const rows = Array.isArray(value) ? value : [];
  const [removed, setRemoved] = React.useState(null);
  React.useEffect(() => { if (!dirty) setRemoved(null); }, [dirty]);
  return (
    <div id={id} className="obj-list">
      {rows.map((row, i) => (
        <div key={i} className="obj-row">
          {spec.fields.map((f) => {
            const fid = `${id}-${i}-${f.path}`;
            const label = t.field(spec.path, f.path);
            return (
              <span key={f.path} className={`obj-field obj-${f.type}`}>
                <label htmlFor={fid}>{label}</label>
                {f.type === "bool"
                  ? <Switch id={fid} value={row[f.path]} disabled={disabled} label={label}
                            onChange={(v) => onChange(rows.map((r, j) => (j === i ? { ...r, [f.path]: v } : r)))} />
                  : <input id={fid} className="control" type="text" value={row[f.path] ?? ""} disabled={disabled}
                           placeholder={PLACEHOLDER[`${spec.path}.${f.path}`]}
                           onChange={(e) => {
                             const v = f.type === "nullable_string" && e.target.value === "" ? null : e.target.value;
                             onChange(rows.map((r, j) => (j === i ? { ...r, [f.path]: v } : r)));
                           }} />}
              </span>
            );
          })}
          <button type="button" className="btn btn-quiet btn-danger obj-remove" disabled={disabled}
                  onClick={() => { setRemoved({ index: i, row }); onChange(rows.filter((_, j) => j !== i)); }}>
            <Icon name="trash" />{t("settings.remove")}
          </button>
        </div>
      ))}
      {removed && (
        <div className="obj-undo" role="status">
          <span>{t("settings.removedRow", { n: removed.index + 1 })}</span>
          <button type="button" className="btn btn-sm" disabled={disabled}
                  onClick={() => { const next = [...rows]; next.splice(Math.min(removed.index, next.length), 0, removed.row); onChange(next); setRemoved(null); }}>
            <Icon name="rotateCcw" />{t("settings.undo")}
          </button>
        </div>
      )}
      <button type="button" className="btn obj-add" disabled={disabled} onClick={() => onChange([...rows, emptyRow(spec.fields)])}>
        <Icon name="plus" />{t("settings.add")}
      </button>
    </div>
  );
}

function Textarea({ id, spec, value, onChange, disabled, describedBy, label }) {
  const t = useT();
  const host = spec.type === "host_list";
  return (
    <textarea id={id} className="control" rows={3} placeholder={t("settings.onePerLine")} disabled={disabled}
              aria-describedby={describedBy} aria-label={label}
              value={(value || []).map((x) => x ?? "").join("\n")}
              onChange={(e) => onChange(e.target.value === "" ? [] : e.target.value.split("\n").map((x) => (host && x === "" ? null : x)))} />
  );
}

// The legacy home layout: shown as a grid; it is changed by dragging on the profiles page.
function SlotList({ id, spec, value, onChange, disabled }) {
  const t = useT();
  const cells = Array.from({ length: 10 }, (_, i) => (value || [])[i] ?? "");
  return (
    <div id={id} className="slot-list">
      <div className="slot-grid">
        {cells.map((x, i) => <span key={i} className={`slot-cell${x ? "" : " is-empty"}`}>{x ? t(`home.${x}`) : i + 1}</span>)}
      </div>
      <span className="row-help">{t("settings.homeLayoutHelp")}</span>
      <button type="button" className="btn btn-sm btn-quiet" disabled={disabled} onClick={() => onChange([...spec.default])}>
        <Icon name="rotateCcw" />{t("settings.resetDefault")}
      </button>
    </div>
  );
}

export function Field({ spec, meta = {}, ...props }) {
  const kind = spec.type;
  if (kind === "bool") return <Switch {...props} />;
  if (kind === "int" || kind === "number") {
    if (meta.widget === "percent") return <Percent {...props} />;
    return <NumberField spec={spec} unit={meta.unit} {...props} />;
  }
  if (kind === "enum" || kind === "enum_int" || kind === "enum_null") {
    if (meta.widget === "segmented") return <Segmented spec={spec} {...props} />;
    return <EnumSelect spec={spec} {...props} />;
  }
  if (kind === "string" || kind === "nullable_string") {
    const { value, onChange, id, disabled, describedBy, label } = props;
    return (
      <input id={id} className="control" type="text" value={value ?? ""} disabled={disabled} aria-describedby={describedBy}
             aria-label={label}
             onChange={(e) => onChange(kind === "nullable_string" && e.target.value === "" ? null : e.target.value)} />
    );
  }
  if (kind === "string_list" || kind === "host_list") {
    if (meta.widget === "chips") return <ChipInput local={kind === "host_list"} {...props} />;
    return <Textarea spec={spec} {...props} />;
  }
  if (kind === "object_list") return <ObjectList spec={spec} {...props} />;
  if (kind === "slot_list") return <SlotList spec={spec} {...props} />;
  return <code className="mono">{JSON.stringify(props.value)}</code>;
}

export const stacked = (spec, meta = {}) => ["object_list", "slot_list"].includes(spec.type) || meta.widget === "chips";
