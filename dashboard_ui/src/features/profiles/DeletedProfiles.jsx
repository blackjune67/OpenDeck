import React from "react";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";

// 삭제한 프로필: 프로필 동작 옆의 버튼에서 펼쳐 보는 작은 패널 (휴지통이 비면 버튼도 숨긴다)
export default function DeletedProfiles({ items, max, onRestore, onPurge }) {
  const t = useT();
  const [open, setOpen] = React.useState(false);
  const ref = React.useRef(null);
  React.useEffect(() => {
    if (!open) return;
    const away = (e) => { if (!ref.current?.contains(e.target)) setOpen(false); };
    const esc = (e) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  return (
    <div className="deleted-profiles" ref={ref}>
      <button type="button" className={`btn btn-quiet${open ? " is-open" : ""}`} aria-expanded={open} aria-controls="deleted-profiles-panel"
              onClick={() => setOpen(!open)}>
        <Icon name="rotateCcw" />{t("profiles.trash")}<span className="count">{items.length}</span>
      </button>
      {open && (
        <div id="deleted-profiles-panel" className="card deleted-panel" role="region" aria-label={t("profiles.trash")}>
          <div className="deleted-head">
            <strong>{t("profiles.trash")}</strong>
            <span className="muted">{t("profiles.trashCount", { n: items.length, max })}</span>
          </div>
          <p className="deleted-note">{t("profiles.trashNote", { max })}</p>
          <ul className="deleted-list">
            {items.map((p) => (
              <li key={p.id} className="trash-row">
                <span className="deleted-name">{p.name}</span>
                <span className="actions">
                  <button type="button" className="btn btn-sm" onClick={() => onRestore(p)}><Icon name="rotateCcw" />{t("profiles.restore")}</button>
                  <button type="button" className="btn btn-sm btn-quiet btn-danger" aria-label={`${t("profiles.deletePermanently")} · ${p.name}`}
                          title={t("profiles.deletePermanently")} onClick={() => onPurge(p)}><Icon name="trash" /></button>
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
