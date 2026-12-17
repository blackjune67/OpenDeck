import React from "react";
import { META, same } from "../../domain/settingsForm.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { Field, stacked } from "./Field.jsx";

export const controlId = (path) => `setting-${path.replace(/[^a-zA-Z0-9_-]/g, "-")}`;

// One setting: name, help, control, reset-to-default and its error.
// `blocker` is the switch that has to be on first; the control is then disabled.
export function SettingRow({ spec, value, changed, error, blocker, disabled, showPath, onChange, onJump, jumpLabel }) {
  const t = useT();
  const meta = META[spec.path] || {};
  const id = controlId(spec.path);
  const name = t.setting(spec.path);
  const help = t.help(spec.path);
  const ids = [help && `${id}-help`, blocker && `${id}-blocked`, meta.restart && `${id}-restart`, meta.inactive && `${id}-inactive`, error && `${id}-error`].filter(Boolean);
  const off = disabled || !!blocker;
  // Only for values with a meaningful default: on a switch it is the toggle itself, and on a
  // list or text it would mean "clear everything".
  const resettable = ["int", "number", "enum", "enum_int", "enum_null"].includes(spec.type) && spec.default !== undefined;
  const atDefault = !resettable || same(value, spec.default);
  const isStacked = stacked(spec, meta);
  // Lists and switches carry their own labels; the row name labels the rest.
  const labelFor = ["bool", "object_list", "slot_list"].includes(spec.type) || meta.widget === "segmented" ? undefined : id;
  return (
    <div className={`row${changed ? " is-changed" : ""}${isStacked ? " is-stacked" : ""}${blocker ? " is-blocked" : ""}${error ? " is-error" : ""}`}
         data-path={spec.path}>
      <span className="row-label">
        <span className="row-name-line">
          {onJump
            ? <button type="button" className="row-name row-jump" onClick={onJump} title={jumpLabel}>{name}<Icon name="arrowRight" /></button>
            : <label className="row-name" htmlFor={labelFor} id={`${id}-label`}>{name}</label>}
          {changed && <span className="changed-mark"><span className="dirty-dot" aria-hidden="true" />{t("settings.unsaved")}</span>}
        </span>
        {help && <span className="row-help" id={`${id}-help`}>{help}</span>}
        {meta.restart && <span className="row-note" id={`${id}-restart`}><Icon name="rotateCw" />{t("settings.restart")}</span>}
        {meta.inactive && <span className="row-note" id={`${id}-inactive`}><Icon name="alert" />{t("settings.inactive")}</span>}
        {blocker && <span className="row-note" id={`${id}-blocked`}><Icon name="lock" />{t("settings.needs", { name: t.setting(blocker) })}</span>}
        {showPath && <code className="row-path">{spec.path}</code>}
      </span>
      <span className="row-control">
        <Field spec={spec} meta={meta} id={id} value={value} disabled={off} invalid={!!error} label={name}
               describedBy={ids.join(" ") || undefined} dirty={changed} onChange={onChange} />
        {!atDefault && !off && (
          <button type="button" className="btn btn-sm btn-quiet reset" onClick={() => onChange(structuredClone(spec.default))}>
            <Icon name="rotateCcw" />{t("settings.resetDefault")}
          </button>
        )}
        {error && <span className="error-text" id={`${id}-error`} role="alert"><Icon name="alert" />{t.error(error)}</span>}
      </span>
    </div>
  );
}
