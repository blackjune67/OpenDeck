import { tapOf } from "../../../domain/pressActions.js";
import React from "react";
import AppPicker from "../app-picker/AppPicker.jsx";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { containsName } from "../../../domain/folderTransfer.js";
import { EMPTY_FOLDER, addSetup, createdSlot, featureSetups, folderSetups, isFeatureSetup, needsApp, planSetup, presets, uniqueName } from "../../../domain/quickSetup.js";

export default function QuickSetup({ pages, assignments, onChange, quickPages = [], navigate, onInteraction }) {
  const t = useT();
  const nameId = React.useId();
  const noteId = React.useId();
  const [name, setName] = React.useState("");
  const [app, setApp] = React.useState(null);
  const [typed, setTyped] = React.useState("");
  const [picking, setPicking] = React.useState(false);
  // Opening a preset is just inspection. Keep unfinished input and the app
  // picker on their original profile until the user adds or cancels.
  const pending = picking || !!app || !!typed;
  React.useEffect(() => {
    if (!pending || !onInteraction) return;
    onInteraction(true);
    return () => onInteraction(false);
  }, [pending]);
  const { existing, at, page, slot } = name ? planSetup(pages, assignments, name) : {};
  // Folder presets need an app: 미디어 for its player, 개발 for what it holds. An empty folder does not.
  const media = !!name && needsApp(name);
  const feature = isFeatureSetup(name);
  const empty = name === EMPTY_FOLDER;
  // An empty folder takes the typed name, or 새 폴더 (새 폴더 1, 2… when taken). A typed name
  // that a folder already uses is refused, as renaming a folder refuses it.
  const defaultName = uniqueName(pages, t("quick.emptyFolderName"));
  const emptyName = typed.trim() || defaultName;
  const taken = empty && !!typed.trim() && containsName(pages, emptyName);
  // Feature chips name the key in the current language; folder chips are the folder's name.
  const label = id => isFeatureSetup(id) ? t("home." + id) : id === EMPTY_FOLDER ? t("quick.emptyFolder") : id;
  const folderName = id => id === EMPTY_FOLDER ? emptyName : id;
  const chip = id => <button key={id} type="button" className="chip-btn" aria-pressed={id === name}
    onClick={() => { setName(id === name ? "" : id); setApp(null); setTyped(""); }}>{label(id)}</button>;
  const close = () => { setName(""); setApp(null); setTyped(""); };
  return <div className="quick-setup">
    <div className="quick-head">
      <span className="quick-title"><Icon name="sparkles" />{t("quick.title")}</span>
    </div>
    <div className="quick-chips" role="group" aria-label={t("quick.title")}>
      <span className="quick-group" role="group" aria-label={t("quick.features")}>{featureSetups.map(chip)}</span>
      <span className="quick-group" role="group" aria-label={t("quick.folders")}>{folderSetups.map(chip)}</span>
    </div>
    {quickPages.map(({ page, name }) => {
      const key = isFeatureSetup(name);
      const slot = pages[page]?.findIndex(k => key ? tapOf(k) === name : k?.pages && k.name === name);
      return slot >= 0 && <p key={page} className="quick-note" role="status">
        {t(key ? "quick.fullKey" : "quick.full", { name: label(name), page: page + 1, slot: slot + 1 })}
      </p>;
    })}
    {name && <div className="setup-plan">{existing ? <div className="setup-row">
      <p className="quick-note" role="status">{feature
        ? t("quick.existsKey", { name: label(name), page: at[0] + 1, slot: at[1] + 1 })
        : <>{name} · {t("home.duplicate")}</>}</p>
      <div className="setup-actions">
        <button type="button" className="btn btn-sm btn-quiet" onClick={close}>{t("dialog.cancel")}</button>
        <button type="button" className="btn btn-sm" onClick={() => {
          // A feature key opens its page with the key selected; a folder opens at its first page.
          navigate(existing, at ? at[0] : 0, at ? at[1] : 0);
          setName("");
        }}>{t(feature ? "quick.openPage" : "quick.open")}</button>
      </div>
    </div> : (() => {
      // One set of buttons, placed next to the input or note it acts on.
      const actions = <div className="setup-actions">
        <button type="button" className="btn btn-sm btn-quiet" onClick={close}>{t("dialog.cancel")}</button>
        <button type="button" className="btn btn-sm btn-primary" disabled={(media && !app) || taken}
                aria-label={t("quick.add", { name: label(name) })} onClick={() => {
          onChange(addSetup(pages, assignments, name, app, emptyName),
            page === pages.length ? { page, name: folderName(name) } : undefined);
          // Select what was made: the new key, or the new folder's first empty slot.
          if (feature) navigate([], page, slot);
          else navigate([[page, slot]], 0, createdSlot(name, app));
          close();
        }}><Icon name="plus" />{label(name)}</button>
      </div>;
      // Where it goes. The name is in the field (or the chip), so the note only says where.
      const where = taken
        ? <p id={noteId} className="error-text setup-note" role="alert"><Icon name="alert" />{t("home.duplicate")}</p>
        : <p id={noteId} className="quick-note setup-note" role="status">
            {empty && <Icon name="home" />}
            {t(feature ? (page === pages.length ? "quick.fullKey" : "quick.placeKey")
              : empty ? (page === pages.length ? "quick.fullEmpty" : "quick.placeEmpty")
              : page === pages.length ? "quick.full" : "quick.place", { name: feature ? label(name) : folderName(name), page: page + 1, slot: slot + 1 })}
          </p>;
      if (empty) return <div className="setup-field">
        <label className="setup-label" htmlFor={nameId}>{t("home.folderName")}</label>
        <span className="setup-input">
          <Icon name="folder" />
          <input id={nameId} className="control" placeholder={defaultName} value={typed}
                 aria-invalid={taken || undefined} aria-describedby={noteId} onChange={e => setTyped(e.target.value)} />
        </span>
        {actions}
        {where}
      </div>;
      if (feature) return <div className="setup-row">{where}{actions}</div>;
      return <>
        <div className="setup-preview">
          <span className="setup-label">{t("quick.contents", { name })}</span>
          <ul className="setup-items">
            {presets[name].map(id => <li key={id}>{t(id === "summary" ? "quick.summary" : "home." + id)}</li>)}
            {app ? <li className="is-app">{app.name}
              <button type="button" className="setup-remove" aria-label={t("quick.removeApp", { name: app.name })} onClick={() => setApp(null)}><Icon name="x" /></button>
            </li> : media && <li className="is-missing">{t("quick.needApp")}</li>}
          </ul>
        </div>
        <div className="setup-row">
          <span className="field-row"><AppPicker key={name} app={app} pages={pages} onPick={setApp} onInteraction={setPicking} /></span>
          {actions}
        </div>
        {where}
      </>;
    })()}</div>}
  </div>;
}
