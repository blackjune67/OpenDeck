import React from "react";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";

// The panel of a folder on keys 1–10: open it first, then its name and look, then what the
// deck does with the key, then moving and the trash. It only lays things out: FolderEditor
// owns the place, the draft and every change, and hands the pieces in.
//   item      the folder; onBegin() pins the place before an edit starts
//   ids       a prefix for element ids
//   name      the rename field's text; onName(text) edits it, onRename(e) submits it
//   onColor(hex), onImage(file), onResetIcon()   change the look
//   appIcon   the "use an app icon" picker
//   hold      the long-press picker from the device editor, if any
//   transfer  the move and duplicate controls
//   manage    whether "Move or duplicate" is open; onManage(open) sets it
//   scope     what moving it to the trash takes along; onTrash() does it
export default function FolderInspector({ item, ids, onBegin, onOpen, name, onName, onRename, onColor, onImage, onResetIcon,
  appIcon, hold, transfer, manage, onManage, scope, onTrash }) {
  const t = useT();
  return <>
    <button type="button" className="btn btn-primary folder-open" onClick={onOpen}>
      <Icon name="folder" />{t("home.openFolder", { name: item.name })}<Icon name="chevronRight" />
    </button>

    <section className="home-field folder-section" aria-labelledby={ids + "settings"}>
      <h4 id={ids + "settings"} className="folder-section-title">{t("home.folderSettings")}</h4>
      <form className="folder-row" onSubmit={onRename}>
        <label className="field-label" htmlFor={ids + "name"}>{t("home.folderNameShort")}</label>
        <div className="field-row">
          <input id={ids + "name"} className="control" placeholder={item.name} value={name} onChange={e => onName(e.target.value)} />
          <button type="submit" className="btn" disabled={!name.trim()}>{t("profiles.rename")}</button>
        </div>
      </form>
      <div className="folder-row">
        <span className="field-label">{t("home.look")}</span>
        <div className="field-row">
          <label className="color-swatch" title={t("home.color")}>
            <input type="color" onClick={() => onBegin?.()} aria-label={t("home.color")} value={item.color || "#7aa2f7"} onChange={e => onColor(e.target.value)} />
            <span>{t("home.color")}</span>
          </label>
          <label className="btn btn-sm file-btn">
            <Icon name="image" />{t("home.icon")}
            <input type="file" onClick={() => onBegin?.()} className="visually-hidden" accept="image/png,image/jpeg,image/webp"
                   onChange={e => { const file = e.target.files[0]; e.target.value = ""; if (file) onImage(file); }} />
          </label>
          {appIcon}
          {item.icon && <button type="button" className="btn btn-sm btn-quiet" onClick={onResetIcon}>{t("home.resetIcon")}</button>}
        </div>
      </div>
    </section>

    <section className="home-field folder-section folder-actions" aria-labelledby={ids + "actions"}>
      <h4 id={ids + "actions"} className="folder-section-title">{t("home.folderActions")}</h4>
      {/* Read-only: a folder key always opens its folder on the deck. */}
      <div className="folder-fixed">
        <span className="field-label">{t("press.tap")}</span>
        <span className="folder-fixed-value">
          {t("home.folderTap")}
          <span className="folder-fixed-lock" role="img" aria-label={t("home.fixedAction")} title={t("home.fixedAction")}>
            <Icon name="lock" />
          </span>
        </span>
      </div>
      {hold}
    </section>

    <details className="home-field folder-manage" open={manage} onToggle={e => onManage(e.currentTarget.open)}>
      <summary><Icon name="chevronRight" />{t("home.moveTitle")}</summary>
      {transfer}
    </details>

    <div className="home-field danger-zone">
      <p className="field-hint">{t("bin.scope", scope)}</p>
      <button type="button" className="btn btn-sm btn-quiet btn-danger" onClick={onTrash}><Icon name="trash" />{t("bin.delete")}</button>
    </div>
  </>;
}
