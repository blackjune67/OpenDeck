import React from "react";
import AppPicker from "./AppPicker.jsx";
import { useT } from "./i18n.jsx";
import { presets, planSetup, addSetup } from "./quickSetup.js";

export default function QuickSetup({ pages, assignments, onChange, quickPages = [], navigate }) {
  const t = useT();
  const [name, setName] = React.useState("");
  const [app, setApp] = React.useState(null);
  const { existing, page, slot } = name ? planSetup(pages, assignments, name) : {};
  const media = name === "미디어";
  return <div className="profile-actions quick-setup">
    <strong>{t("quick.title")}</strong>
    {Object.keys(presets).map(label =>
      <button key={label} type="button" className="btn" aria-pressed={label === name}
              onClick={() => { setName(label === name ? "" : label); setApp(null); }}>{label}</button>)}
    {quickPages.map(({ page, name }) => {
      const slot = pages[page]?.findIndex(key => key?.pages && key.name === name);
      return slot >= 0 && <span key={page} role="status">
        {t("quick.full", { name, page: page + 1, slot: slot + 1 })}
      </span>;
    })}
    {name && <div className="setup-plan">{existing ? <>
      <span role="status">{name} · {t("home.duplicate")}</span>
      <button type="button" className="btn" onClick={() => {
        navigate(existing, 0);
        setName("");
      }}>{t("quick.open")}</button>
    </> : <>
      <span>{presets[name].map(id => t("home." + id)).join(" · ")}
        {name === "모니터링" && " (CPU · " + t("quick.metrics") + ")"}
        {app ? " + " + app.name : media && " + " + t("apps.pick")}</span>
      <AppPicker key={name} app={app} pages={pages} onPick={setApp} />
      {app && <button type="button" className="btn btn-quiet" onClick={() => setApp(null)}>− {app.name}</button>}
      <span role="status">{t(page === pages.length ? "quick.full" : "quick.place",
        { name, page: page + 1, slot: slot + 1 })}</span>
      <button type="button" className="btn btn-primary" disabled={media && !app} onClick={() => {
        onChange(addSetup(pages, assignments, name, app),
          page === pages.length ? { page, name } : undefined);
        navigate([[page, slot]], 0);
        setName("");
        setApp(null);
      }}>+ {name}</button>
    </>}</div>}
  </div>;
}
