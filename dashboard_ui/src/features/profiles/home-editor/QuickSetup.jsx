import React from "react";
import AppPicker from "../app-picker/AppPicker.jsx";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { presets, planSetup, addSetup } from "../../../domain/quickSetup.js";

export default function QuickSetup({ pages, assignments, onChange, quickPages = [], navigate }) {
  const t = useT();
  const [name, setName] = React.useState("");
  const [app, setApp] = React.useState(null);
  const { existing, page, slot } = name ? planSetup(pages, assignments, name) : {};
  const media = name === "미디어";
  const close = () => { setName(""); setApp(null); };
  return <div className="quick-setup">
    <div className="quick-head">
      <span className="quick-title"><Icon name="sparkles" />{t("quick.title")}</span>
      <span className="quick-desc">{t("quick.desc")}</span>
    </div>
    <div className="quick-chips" role="group" aria-label={t("quick.title")}>
      {Object.keys(presets).map(label =>
        <button key={label} type="button" className="chip-btn" aria-pressed={label === name}
                onClick={() => { setName(label === name ? "" : label); setApp(null); }}>{label}</button>)}
    </div>
    {quickPages.map(({ page, name }) => {
      const slot = pages[page]?.findIndex(key => key?.pages && key.name === name);
      return slot >= 0 && <p key={page} className="quick-note" role="status">
        {t("quick.full", { name, page: page + 1, slot: slot + 1 })}
      </p>;
    })}
    {name && <div className="setup-plan">{existing ? <>
      <p className="quick-note" role="status">{name} · {t("home.duplicate")}</p>
      <div className="setup-actions">
        <button type="button" className="btn btn-sm btn-quiet" onClick={close}>{t("dialog.cancel")}</button>
        <button type="button" className="btn btn-sm" onClick={() => {
          navigate(existing, 0);
          setName("");
        }}>{t("quick.open")}</button>
      </div>
    </> : <>
      <div className="setup-preview">
        <span className="setup-label">{t("quick.contents", { name })}</span>
        <ul className="setup-items">
          {presets[name].map(id => <li key={id}>{t(id === "summary" ? "quick.summary" : "home." + id)}</li>)}
          {name === "모니터링" && <li className="is-sub">CPU · {t("quick.metrics")}</li>}
          {app ? <li className="is-app">{app.name}
            <button type="button" className="setup-remove" aria-label={t("quick.removeApp", { name: app.name })} onClick={() => setApp(null)}><Icon name="x" /></button>
          </li> : media && <li className="is-missing">{t("quick.needApp")}</li>}
        </ul>
        <div className="field-row">
          <AppPicker key={name} app={app} pages={pages} onPick={setApp} />
        </div>
      </div>
      <p className="quick-note" role="status">{t(page === pages.length ? "quick.full" : "quick.place",
        { name, page: page + 1, slot: slot + 1 })}</p>
      <div className="setup-actions">
        <button type="button" className="btn btn-sm btn-quiet" onClick={close}>{t("dialog.cancel")}</button>
        <button type="button" className="btn btn-sm btn-primary" disabled={media && !app} onClick={() => {
          onChange(addSetup(pages, assignments, name, app),
            page === pages.length ? { page, name } : undefined);
          navigate([[page, slot]], 0);
          close();
        }}>+ {name}</button>
      </div>
    </>}</div>}
  </div>;
}
