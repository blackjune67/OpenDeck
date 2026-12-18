import React from "react";
import { sendJson } from "../../shared/api/client.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { Select } from "../../shared/ui/Select.jsx";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import { actionName } from "../../shared/deck/slotLabels.js";
import { tapOf } from "../../domain/pressActions.js";
import { isFolder } from "../../domain/folderTransfer.js";
import { LAYOUT_FORMAT, layoutFormat } from "../../domain/deviceEditor.js";
import { choose, defaultChoices, destinations, isHeld, moveTo, needsChoice, ready, resolutions } from "../../domain/layoutMigration.js";

// A layout value or a key's action, as a name.
function valueName(v, deck, t) {
  if (!v) return t("home.empty");
  if (v === "none") return t("action.keyOff");
  if (isFolder(v)) return t("change.folder", { name: v.name });
  if (v.type === "app") return v.name || v.path;
  const home = t("home." + v);
  return home !== "home." + v ? home : actionName(v, deck, t) ?? String(v);
}

const spot = (to, t) => t(to.new_page ? "migration.newPageSlot" : "migration.slot", { page: to.page + 1, n: to.slot + 1 });

function Entry({ entry, entries, choices, setChoices, deck, leftover }) {
  const t = useT();
  const toId = React.useId();
  const n = entry.slot + 1;
  const assigned = valueName(entry.assigned, deck, t);
  const held = actionName(entry.item?.long_press, deck, t);
  const item = valueName(tapOf(entry.item), deck, t) + (held ? ` · ${t("press.hold")} · ${held}` : "");
  if (isHeld(entry)) {
    return <li className="migration-entry is-held" role="alert">
      <Icon name="alert" />{t("migration.held", { n, value: assigned, why: t(`migration.reason.${entry.reason}`) })}
    </li>;
  }
  const why = entry.reason ? t(`migration.reason.${entry.reason}`) : "";
  if (!needsChoice(entry)) {
    return <li className={entry.case === "drop" ? "migration-entry is-dropped" : "migration-entry"}>
      {t(`migration.case.${entry.case === "drop" && !entry.item ? "drop_empty" : entry.case}`, { n, value: assigned, item, why })}
    </li>;
  }
  const c = choices[entry.key] || {};
  const options = destinations(entry, entries, choices);
  // "(what the deck does now)" marks the side the deck shows: the covering key in format 1,
  // the slot's own item for keys an older version wrote back in format 2.
  const keepOptions = leftover
    ? entry.case === "both"
      ? [["item", t("migration.keepItemNow", { value: assigned, item })], ["assigned", t("migration.keepAssignedPlain", { value: assigned, item })]]
      : [["show", t("migration.showAgainNow", { item })], ["assigned", t("migration.keepOffPlain", { item })]]
    : entry.case === "both"
      ? [["assigned", t("migration.keepAssigned", { value: assigned, item })], ["item", t("migration.keepItem", { value: assigned, item })]]
      : [["assigned", t("migration.keepOff", { item })], ["show", t("migration.showAgain", { item })]];
  return (
    <li className="migration-entry">
      <p>{t(`${leftover ? "migration.caseLeftover" : "migration.case"}.${entry.case}`, { n, value: assigned, item })}</p>
      <div className="migration-choice" role="radiogroup" aria-label={t("migration.choiceFor", { n })}>
        {keepOptions.map(([keep, label]) => (
          <label key={keep} className="radio-row">
            <input type="radio" name={entry.key} checked={c.keep === keep} onChange={() => setChoices(choose(entries, choices, entry.key, keep))} />
            <span>{label}</span>
          </label>
        ))}
      </div>
      {c.keep && c.keep !== "show" && (
        <div className="migration-to">
          <span id={toId}>{t("migration.moveTo", { value: c.keep === "item" ? assigned : item })}</span>
          <span className="migration-target">
            <Select labelledBy={toId} value={c.to ? `${c.to.page}:${c.to.slot}` : ""}
                    options={options.map((o) => ({ value: `${o.page}:${o.slot}`, label: spot(o, t) }))}
                    onChange={(v) => setChoices(moveTo(choices, entry.key, options.find((o) => `${o.page}:${o.slot}` === v)))} />
          </span>
        </div>
      )}
    </li>
  );
}

// Offers to move keys 1–10 into the layout after a preview: once in format 1, and again in
// format 2 only for keys an older OpenDeck wrote back (`layout_leftovers`). `dirty`: the open
// draft has unsaved changes, which must be saved or discarded first. `onDone(state)` receives
// the new deck state and the backup path.
export default function LayoutMigration({ deck, dirty, onDone }) {
  const t = useT();
  const [plan, setPlan] = React.useState(null);
  const [choices, setChoices] = React.useState({});
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  const leftover = layoutFormat(deck) >= LAYOUT_FORMAT;
  if (leftover && !(deck?.layout_leftovers > 0)) return null;

  const open = async () => {
    setError("");
    const r = await sendJson("GET", "api/deck/migration").catch(() => null);
    if (!r?.ok) return setError(t("serverUnreachable"));
    setPlan(r.body);
    setChoices(defaultChoices(r.body.entries, { leftover }));
  };
  const apply = async () => {
    setBusy(true);
    const r = await sendJson("POST", "api/deck/migration", { basis: plan.basis, resolutions: resolutions(plan.entries, choices) })
      .catch(() => ({ ok: false, body: { error: t("serverUnreachable") } }));
    setBusy(false);
    if (r.ok) {
      setPlan(null);
      onDone(r.body);
      return;
    }
    if (r.body?.error === "migration_changed") {
      await open();
      setError(t("migration.changed"));
      return;
    }
    setError(t.error(r.body?.message || r.body?.error) || t("serverUnreachable"));
  };

  const entries = plan?.entries || [];
  const groups = [];
  for (const e of entries) {
    const id = `${e.bucket}:${e.profile}`;
    let g = groups.find((x) => x.id === id);
    if (!g) groups.push((g = { id, name: e.name || e.profile, trash: e.bucket === "trash", entries: [] }));
    g.entries.push(e);
  }
  const held = entries.some(isHeld);
  return (
    <>
      <div className="notice migration-banner" role="status">
        <Icon name="layers" />
        <span>{t(dirty ? "migration.bannerDirty" : leftover ? "migration.bannerLeftover" : "migration.banner")}</span>
        <button type="button" className="btn btn-sm" disabled={dirty} onClick={open}>{t("migration.preview")}</button>
        {!plan && error && <span className="error-text">{error}</span>}
      </div>
      {plan && (
        <ConfirmDialog title={t("migration.title")} buttons={[
          { label: t("migration.apply"), disabled: busy || dirty || !ready(entries, choices), onClick: apply },
          { label: t("dialog.cancel"), onClick: () => { setPlan(null); setError(""); } },
        ]}>
          <p>{t(leftover ? "migration.introLeftover" : "migration.intro")}</p>
          {groups.length === 0 && <p className="muted">{t("migration.nothing")}</p>}
          {groups.map((g) => (
            <section key={g.id} className="migration-profile">
              <h4>{g.trash ? t("migration.trashed", { name: g.name }) : g.name}</h4>
              <ul className="change-list">
                {g.entries.map((e) => <Entry key={e.key} entry={e} entries={entries} choices={choices} setChoices={setChoices} deck={deck} leftover={leftover} />)}
              </ul>
            </section>
          ))}
          {held && <p className="error-text" role="alert"><Icon name="alert" />{t("migration.heldHint")}</p>}
          <p className="field-hint">{t(leftover ? "migration.backupLeftover" : "migration.backup")}</p>
          {error && <p className="error-text" role="alert">{error}</p>}
        </ConfirmDialog>
      )}
    </>
  );
}
