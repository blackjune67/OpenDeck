import React from "react";
import { useT } from "../../shared/i18n/i18n.jsx";
import { slotName } from "../../shared/deck/slotLabels.js";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import { withLinked } from "../../domain/draftConflict.js";

// A unit of draftConflict.js as a person reads it.
export function unitName(id, t) {
  const [kind, ...rest] = id.split(":");
  if (kind === "key" || kind === "input") return slotName(rest.join(":"), t);
  if (kind === "hold") return slotName(rest.join(":"), t) + " · " + t("press.hold");
  if (kind === "clock") return t("clock.design");
  return t(`conflict.${kind}`);
}

// The profile changed elsewhere since editing began. Shows what changed there and what
// changed here; the user picks which of their changes to apply again on the latest
// profile (then saves again), takes the latest and drops theirs, or keeps editing.
export default function ConflictDialog({ clash, onReapply, onLatest, onKeep }) {
  const t = useT();
  const [chosen, setChosen] = React.useState(() => new Set(clash.mine));
  const linked = clash.linked || [];
  const groupOf = (id) => linked.find((g) => g.includes(id)) || [id];
  // A unit linked to another (a folder deleted or restored: layout and trash) turns on and
  // off with it.
  const toggle = (id) => setChosen((c) => {
    const next = new Set(c);
    const on = !next.has(id);
    for (const u of groupOf(id)) on ? next.add(u) : next.delete(u);
    return new Set(withLinked(next, linked));
  });
  return (
    <ConfirmDialog title={t("conflict.title")} buttons={[
      { label: t("conflict.reapply"), disabled: chosen.size === 0, onClick: () => onReapply([...chosen]) },
      { label: t("conflict.useLatest"), onClick: onLatest },
      { label: t("dialog.keepEditing"), onClick: onKeep },
    ]}>
      <p>{t("conflict.intro")}</p>
      {clash.theirs.length > 0 && <>
        <p className="conflict-head">{t("conflict.theirs")}</p>
        <ul className="change-list">{clash.theirs.map((id) => <li key={id}>{unitName(id, t)}</li>)}</ul>
      </>}
      <p className="conflict-head">{t("conflict.mine")}</p>
      <ul className="change-list conflict-mine">
        {clash.mine.map((id) => (
          <li key={id}>
            <label>
              <input type="checkbox" checked={chosen.has(id)} onChange={() => toggle(id)} />
              {" "}{unitName(id, t)}
              {clash.both.includes(id) && <strong className="conflict-both"> · {t("conflict.both")}</strong>}
              {groupOf(id).length > 1 && <span className="field-hint conflict-linked"> · {t("conflict.linked")}</span>}
            </label>
          </li>
        ))}
      </ul>
    </ConfirmDialog>
  );
}
