import React from "react";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import DeletedProfiles from "./DeletedProfiles.jsx";

// Profile tabs with in-place rename, and the profile commands. The page owns the state
// and the requests; this only draws and reports clicks.
export default function ProfileToolbar({
  deck, editId, activeId, atLimit, renaming, nameDraft, onNameDraft,
  onSelect, onStartRename, onCommitRename, onCancelRename, onCreate, onActivate, onRemove, onRestore, onPurge,
}) {
  const t = useT();
  return (
    <div className="toolbar">
      <div className="profile-tabs" role="group" aria-label={t("profiles.list")}>
        {deck.profiles.items.map((p) => (
          renaming && p.id === editId ? (
            <form key={p.id} className="profile-tab is-selected is-editing" onSubmit={(e) => { e.preventDefault(); onCommitRename(); }}>
              <input
                autoFocus
                className="rename-input"
                aria-label={t("profiles.renameAction", { name: p.name })}
                title={t("profiles.renameHint")}
                value={nameDraft}
                maxLength={32}
                size={Math.max(4, nameDraft.length + 1)}
                onFocus={(e) => e.target.select()}
                onChange={(e) => onNameDraft(e.target.value)}
                onKeyDown={(e) => { if (e.key === "Escape") { e.preventDefault(); onCancelRename(); } }}
                onBlur={onCommitRename}
              />
              <button type="submit" className="tab-icon" aria-label={t("dialog.save")} onMouseDown={(e) => e.preventDefault()}><Icon name="check" /></button>
            </form>
          ) : (
            <button key={p.id} type="button" className={`profile-tab${p.id === editId ? " is-selected" : ""}`}
                    aria-pressed={p.id === editId} onClick={() => onSelect(p.id)}
                    onDoubleClick={() => p.id === editId && onStartRename()}>
              {p.id === activeId && <span className="lamp is-on" aria-hidden="true" />}
              {p.name}
              {p.id === activeId && <span className="tab-note">{t("profiles.onDevice")}</span>}
            </button>
          )
        ))}
        <button type="button" className="profile-tab is-add" disabled={atLimit} title={atLimit ? t("profiles.atLimit") : ""} onClick={() => onCreate()}>
          <Icon name="plus" />{t("profiles.new")}
        </button>
      </div>
      <div className="profile-actions">
        <button type="button" className="btn btn-quiet" onClick={onStartRename} disabled={renaming}><Icon name="pencil" />{t("profiles.rename")}</button>
        <button type="button" className="btn btn-quiet" disabled={atLimit} onClick={() => onCreate(editId)}><Icon name="copy" />{t("profiles.duplicate")}</button>
        <button type="button" className="btn btn-quiet" disabled={editId === activeId}
                onClick={onActivate}>
          <Icon name="zap" />{t("profiles.makeActive")}
        </button>
        <button type="button" className="btn btn-quiet btn-danger" disabled={deck.profiles.items.length <= 1} onClick={() => onRemove(editId)}><Icon name="trash" />{t("profiles.delete")}</button>
        {deck.profiles.trash.length > 0 && (
          <DeletedProfiles items={deck.profiles.trash} max={deck.profiles.max_trash}
            onRestore={onRestore} onPurge={onPurge} />
        )}
      </div>
    </div>
  );
}
