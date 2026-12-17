import React from "react";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { deletionScope, restoreFolder, restorePlan } from "../../../domain/folderTrash.js";

function Restore({ pages, assignments, trash, entry, onChange }) {
  const t = useT();
  const [names, setNames] = React.useState(new Map());
  const [error, setError] = React.useState("");
  const plan = restorePlan(pages, assignments, entry);
  return <li className="bin-row">
    <span className="bin-name"><Icon name="folder" />{entry.folder.name}</span>
    {plan.error ? <span className="field-hint" role="status">{t(plan.error)}</span> : <>
      <span className="field-hint">{t(plan.alternate ? "bin.alternate" : "bin.original", {
        parent: plan.parent || t("home.root"), page: plan.page + 1, slot: plan.slot + 1,
      })}</span>
      {plan.conflicts.map(name => <label key={name} className="bin-rename">
        <span>{t("bin.rename", { name })}</span>
        <input className="control" value={names.get(name) || ""}
               onChange={e => {
                 setError("");
                 setNames(new Map(names).set(name, e.target.value));
               }} />
      </label>)}
      <button type="button" className="btn btn-sm" disabled={plan.conflicts.some(name => !names.get(name)?.trim())}
              onClick={() => {
                const result = restoreFolder(pages, trash, assignments, entry, plan.conflicts.map(name => names.get(name)));
                if (result.error) return setError(result.error);
                onChange(result);
              }}>
        <Icon name="rotateCcw" />{t("profiles.restore")}
      </button>
      {error && <span role="alert" className="error-text">{t(error)}</span>}
    </>}
  </li>;
}

export default function FolderTrash({ saved, emptied, trash, pages, assignments, onChange }) {
  const t = useT();
  const pending = [...emptied, ...trash].filter(entry => !saved.some(old => old.id === entry.id));
  // Nothing to restore or to confirm: keep the editor quiet.
  if (!trash.length && !emptied.length) return null;
  return <section className="folder-bin">
    <div className="folder-bin-head">
      <strong><Icon name="trash" />{t("bin.title")} <span className="count">{trash.length}</span></strong>
      {trash.length > 0 && <button type="button" className="btn btn-sm btn-quiet btn-danger"
        onClick={() => onChange({ pages, trash: [], emptied: [...emptied, ...trash] })}>{t("bin.empty")}</button>}
    </div>
    {pending.map(entry => <p className="field-hint" role="status" key={entry.id}>{t("bin.scope", deletionScope(entry.folder))}</p>)}
    {trash.length > 0 && <ul className="bin-list">
      {trash.map(entry => <Restore key={entry.id} {...{ entry, pages, assignments, trash, onChange }} />)}
    </ul>}
    {emptied.length > 0 &&
      <p className="field-hint" role="status">{t("bin.emptyDraft")}</p>}
  </section>;
}
