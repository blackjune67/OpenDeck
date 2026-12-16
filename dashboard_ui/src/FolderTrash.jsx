import React from "react";
import { useT } from "./i18n.jsx";
import { deletionScope, restoreFolder, restorePlan } from "./folderTrash.js";

function Restore({ pages, assignments, trash, entry, onChange }) {
  const t = useT();
  const [names, setNames] = React.useState(new Map());
  const [error, setError] = React.useState("");
  const plan = restorePlan(pages, assignments, entry);
  return <div className="profile-actions">
    <strong>{entry.folder.name}</strong>
    {plan.error ? <span role="status">{t(plan.error)}</span> : <>
      <span>{t(plan.alternate ? "bin.alternate" : "bin.original", {
        parent: plan.parent || t("home.root"), page: plan.page + 1, slot: plan.slot + 1,
      })}</span>
      {plan.conflicts.map(name => <label key={name}>
        {t("bin.rename", { name })}
        <input className="rename-input" value={names.get(name) || ""}
               onChange={e => {
                 setError("");
                 setNames(new Map(names).set(name, e.target.value));
               }} />
      </label>)}
      <button type="button" className="btn" disabled={plan.conflicts.some(name => !names.get(name)?.trim())}
              onClick={() => {
                const result = restoreFolder(pages, trash, assignments, entry, plan.conflicts.map(name => names.get(name)));
                if (result.error) return setError(result.error);
                onChange(result);
              }}>
        {t("profiles.restore")}
      </button>
      {error && <span role="alert">{t(error)}</span>}
    </>}
  </div>;
}

export default function FolderTrash({ saved, emptied, trash, pages, assignments, onChange }) {
  const t = useT();
  const pending = [...emptied, ...trash].filter(entry => !saved.some(old => old.id === entry.id));
  return <section className="trash">
    <strong>{t("bin.title")} ({trash.length})</strong>
    {pending.map(entry => <span role="status" key={entry.id}>{t("bin.scope", deletionScope(entry.folder))}</span>)}
    {trash.map(entry => <Restore key={entry.id} {...{ entry, pages, assignments, trash, onChange }} />)}
    {trash.length > 0 && <button type="button" className="btn btn-danger"
      onClick={() => onChange({ pages, trash: [], emptied: [...emptied, ...trash] })}>{t("bin.empty")}</button>}
    {emptied.length > 0 &&
      <span role="status">{t("bin.emptyDraft")}</span>}
  </section>;
}
