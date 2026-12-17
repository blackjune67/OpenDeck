import React from "react";
import AppPicker from "../app-picker/AppPicker.jsx";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { featureSetups, isFeatureSetup, presets, planSetup, addSetup } from "../../../domain/quickSetup.js";

export default function QuickSetup({ pages, assignments, onChange, quickPages = [], navigate, onOpen }) {
  const t = useT();
  const [name, setName] = React.useState("");
  const [app, setApp] = React.useState(null);
  const { existing, at, page, slot } = name ? planSetup(pages, assignments, name) : {};
  // Folder presets need an app: 미디어 for its player, 개발 for what it holds.
  const media = !!name && !isFeatureSetup(name);
  const feature = isFeatureSetup(name);
  // Feature chips name the key in the current language; folder chips are the folder's name.
  const label = id => isFeatureSetup(id) ? t("home." + id) : id;
  const chip = id => <button key={id} type="button" className="chip-btn" aria-pressed={id === name}
    onClick={() => { if (id !== name) onOpen?.(); setName(id === name ? "" : id); setApp(null); }}>{label(id)}</button>;
  const close = () => { setName(""); setApp(null); };
  return <div className="quick-setup">
    <div className="quick-head">
      <span className="quick-title"><Icon name="sparkles" />{t("quick.title")}</span>
      <span className="quick-desc">{t("quick.desc")}</span>
    </div>
    <div className="quick-chips" role="group" aria-label={t("quick.title")}>
      <span className="quick-group" role="group" aria-label={t("quick.features")}>{featureSetups.map(chip)}</span>
      <span className="quick-group" role="group" aria-label={t("quick.folders")}>{Object.keys(presets).map(chip)}</span>
    </div>
    {quickPages.map(({ page, name }) => {
      const key = isFeatureSetup(name);
      const slot = pages[page]?.findIndex(k => key ? k === name : k?.pages && k.name === name);
      return slot >= 0 && <p key={page} className="quick-note" role="status">
        {t(key ? "quick.fullKey" : "quick.full", { name: label(name), page: page + 1, slot: slot + 1 })}
      </p>;
    })}
    {name && <div className="setup-plan">{existing ? <>
      <p className="quick-note" role="status">{feature
        ? t("quick.existsKey", { name: label(name), page: at[0] + 1, slot: at[1] + 1 })
        : <>{name} · {t("home.duplicate")}</>}</p>
      <div className="setup-actions">
        <button type="button" className="btn btn-sm btn-quiet" onClick={close}>{t("dialog.cancel")}</button>
        <button type="button" className="btn btn-sm" onClick={() => {
          navigate(existing, at ? at[0] : 0);
          setName("");
        }}>{t(feature ? "quick.openPage" : "quick.open")}</button>
      </div>
    </> : <>
      {!feature && <div className="setup-preview">
        <span className="setup-label">{t("quick.contents", { name })}</span>
        <ul className="setup-items">
          {presets[name].map(id => <li key={id}>{t(id === "summary" ? "quick.summary" : "home." + id)}</li>)}
          {app ? <li className="is-app">{app.name}
            <button type="button" className="setup-remove" aria-label={t("quick.removeApp", { name: app.name })} onClick={() => setApp(null)}><Icon name="x" /></button>
          </li> : media && <li className="is-missing">{t("quick.needApp")}</li>}
        </ul>
        <div className="field-row">
          <AppPicker key={name} app={app} pages={pages} onPick={setApp} />
        </div>
      </div>}
      <p className="quick-note" role="status">{t(feature ? (page === pages.length ? "quick.fullKey" : "quick.placeKey")
        : page === pages.length ? "quick.full" : "quick.place", { name: label(name), page: page + 1, slot: slot + 1 })}</p>
      <div className="setup-actions">
        <button type="button" className="btn btn-sm btn-quiet" onClick={close}>{t("dialog.cancel")}</button>
        <button type="button" className="btn btn-sm btn-primary" disabled={media && !app} onClick={() => {
          onChange(addSetup(pages, assignments, name, app),
            page === pages.length ? { page, name } : undefined);
          if (feature) navigate([], page);
          else navigate([[page, slot]], 0);
          close();
        }}>+ {label(name)}</button>
      </div>
    </>}</div>}
  </div>;
}
