import TransferControls from "./TransferControls.jsx";
import FolderTrash from "./FolderTrash.jsx";
import { deletionScope, trashFolder } from "./folderTrash.js";
import { containsName, isFolder as folder, reservedSlot, transferTo } from "./folderTransfer.js";
import AppPicker, { fallbackIcon, useMissingApps } from "./AppPicker.jsx";
import React from "react";
import { useT } from "./i18n.jsx";

import QuickSetup from "./QuickSetup.jsx";
import { blankPage, newFolder, presets } from "./quickSetup.js";

const features = ["summary", "limits", "agents", "machines", "stocks", ...presets["미디어"]];

function FolderIcon({ item }) {
  return <span className="folder-preview" aria-hidden="true">
    {item.icon && <img draggable={false} width="36" height="36" alt="" src={"data:image/png;base64," + item.icon} />}
    <svg width="32" height="28" viewBox="0 0 32 28">
      <path d="M2 6Q2 3 5 3H13L17 7H27Q30 7 30 10V22Q30 25 27 25H5Q2 25 2 22Z"
            stroke="white" strokeWidth="2" fill={item.color || "#7aa2f7"} />
    </svg>
  </span>;
}

export default function FolderEditor({ pages, assignments, assignmentLabel, onChange, quickPages, saved = [], trash = [], emptied = [], onTrash }) {
  const t = useT();
  const dragged = React.useRef(null);
  const [path, setPath] = React.useState([]);
  const [page, setPage] = React.useState(0);
  const [slot, setSlot] = React.useState(0);
  const [name, setName] = React.useState("");
  const [error, setError] = React.useState("");
  const locate = root => path.reduce((current, [p, i]) => current?.[p]?.[i]?.pages, root);
  const current = locate(pages);
  const navigate = (nextPath, nextPage) => {
    setPath(nextPath);
    setPage(nextPage);
    select(0);
  };
  const select = i => {
    setSlot(i);
    setName("");
    setError("");
  };
  // Discard or a remote edit can remove the folder being viewed.
  React.useEffect(() => {
    if (!current?.[page]) navigate([], 0);
  }, [current, page]);
  const missing = useMissingApps(current?.[page] || []);
  const latest = React.useRef();
  latest.current = current?.[page]?.[slot];
  if (!current?.[page]) return null;

  const keys = current[page];
  const key = keys[slot];
  const reserved = i => reservedSlot(assignments, path, page, i);
  const parent = path.slice(0, -1);
  const transfer = (to, duplicate = false, from = { path, page, slot }, focus = slot) => {
    const result = transferTo(pages, from, to, duplicate, assignments);
    if (!result) return;
    if (result.error) return setError(t(result.error));
    onChange(result.pages);
    select(focus);
  };
  const child = i => ({ path: [...path, [page, i]] });
  const canDrop = (from, i) => from && (i === undefined ||
    (!reserved(i) && (from.page !== page || from.slot !== i)));
  const dropTarget = (to, i) => ({
    onDragOver(e) {
      const from = dragged.current;
      if (!canDrop(from, i)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = "move";
    },
    onDrop(e) {
      e.preventDefault();
      const from = dragged.current;
      dragged.current = null;
      if (!canDrop(from, i)) return;
      const target = i !== undefined && e.shiftKey ? { path, page, slot: i } : to;
      transfer(target, false, from, i ?? slot);
    },
  });
  const slotTarget = (item, i) => {
    if (folder(item)) return child(i);
    if (item === "up" && path.length) return { path: parent };
    return { path, page, slot: i };
  };
  const update = change => {
    const next = structuredClone(pages);
    change(locate(next));
    onChange(next);
    select(slot);
  };
  const replace = value => update(list => { list[page][slot] = value; });
  const submit = e => {
    e.preventDefault();
    const label = name.trim();
    if (!label) return;
    if (containsName(pages, label, key)) return setError(t("home.duplicate"));
    replace(folder(key) ? { ...key, name: label } : newFolder(label));
  };
  let branch = pages;
  const crumbs = path.map(([p, i], depth) => {
    const child = branch[p][i];
    branch = child.pages;
    const label = <span key={depth}> / {child.name}</span>;
    if (depth + 1 === path.length) return label;
    const ancestor = path.slice(0, depth + 1);
    return <button key={depth} type="button" className="transfer-crumb" {...dropTarget({ path: ancestor })}
      onClick={() => navigate(ancestor, path[depth + 1][0])}>{label}</button>;
  });
  return (
    <section className="deck-wrap folder-editor">
      <QuickSetup {...{ pages, assignments, onChange, quickPages, navigate }} />
      <div className="profile-actions">
        <strong>{path.length ? <button type="button" className="transfer-crumb" {...dropTarget({ path: [] })}
          onClick={() => navigate([], path[0][0])}>{t("home.root")}</button> : t("home.root")}{crumbs}</strong>
        {path.length > 0 && <button className="btn transfer-up" {...dropTarget({ path: parent })} onClick={() => navigate(parent, path.at(-1)[0])}>↑ {t("home.up")}</button>}
        <select aria-label={t("profiles.page")} value={page} onChange={e => navigate(path, Number(e.target.value))}>
          {current.map((_, i) => <option key={i} value={i}>{t("profiles.page")} {i + 1}</option>)}
        </select>
        <button className="btn" onClick={() => {
          update(list => list.push(blankPage()));
          navigate(path, current.length);
        }}>+ {t("profiles.page")}</button>
      </div>
      <small className="transfer-hint">{t("home.dragHint")}</small>
      {current.length > 1 && <div className="profile-actions transfer-pages">
        <small>{t("home.pageDrag")}</small>
        {current.map((_, p) => <button key={p} type="button" className="btn transfer-page"
          aria-current={p === page ? "page" : undefined}
          onClick={() => navigate(path, p)}
          onDragEnter={() => { if (dragged.current && p !== page) navigate(path, p); }}
          {...dropTarget({ path, page: p })}>{t("profiles.page")} {p + 1}</button>)}
      </div>}
      <div className="folder-slots">
        {keys.map((item, i) => (
          <button key={i} className={slot === i ? "btn btn-primary" : "btn"} aria-pressed={slot === i}
                  style={item?.type === "app" ? { flexWrap: "wrap", whiteSpace: "normal", overflowWrap: "anywhere", padding: 4 } : undefined}
                  draggable={!!item && !reserved(i)}
                  onDragStart={e => {
                    dragged.current = { path, page, slot: i };
                    e.dataTransfer.effectAllowed = "move";
                    e.dataTransfer.setData("text/plain", String(i));
                  }}
                  onDragEnd={() => { dragged.current = null; }}
                  {...dropTarget(slotTarget(item, i), i)}
                  onClick={() => select(i)}>
            {i + 1} · {reserved(i) ? assignmentLabel?.(i) || t("profiles.none") : item?.type === "app" ? <>
              {item.icon && <img draggable={false} width="36" height="36" alt="" src={"data:image/png;base64," + item.icon} />}
              <span title={item.path}>{item.name}{missing.includes(item.path) && <strong className="error-text"> · {t("apps.missing")}</strong>}</span>
            </> : folder(item) ? <><FolderIcon item={item} />{item.name}</> : item ? t("home." + item) : "—"}
          </button>
        ))}
      </div>
      {key && !reserved(slot) && <TransferControls key={JSON.stringify([path, page, slot])}
        {...{ pages, assignments, path, page, slot, transfer }} />}
      <form className="profile-actions" onSubmit={submit}>
        {reserved(slot) ? null : folder(key)
          ? <button type="button" className="btn" onClick={() => navigate([...path, [page, slot]], 0)}>📁 {key.name} →</button>
          : <select aria-label={t("home.root")} value={key?.type === "app" ? "app" : key} onChange={e => replace(e.target.value)}>
              {key?.type === "app" && <option value="app">{key.name}</option>}
              <option value="">—</option>
              {[...features, "page_prev", "page_next", "up", "home"].map(id => <option key={id} value={id}>{t("home." + id)}</option>)}
            </select>}
        {!reserved(slot) && (!key || key.type === "app") &&
          <AppPicker key={JSON.stringify([path, page, slot])} app={key} pages={pages} onPick={replace} />}
        {reserved(slot) ? <span>{t("home.assigned")}</span> : (folder(key) || (!key && path.length < 2)) && <>
          <input className="rename-input" placeholder={t("home.folder")} aria-label={t("home.folder")}
                 value={name} onChange={e => { setName(e.target.value); setError(""); }} />
          <button className="btn" disabled={!name.trim()}>{folder(key) ? t("profiles.rename") : "+ " + t("home.folder")}</button>
        </>}
        {error && <span role="alert" className="error-text">{error}</span>}
      </form>
      {!reserved(slot) && folder(key) && <div className="profile-actions">
        <label>{t("home.color")} <input type="color" value={key.color || "#7aa2f7"}
          onChange={e => replace({ ...key, color: e.target.value })} /></label>
        {key.icon && <img width="36" height="36" alt="" src={"data:image/png;base64," + key.icon} />}
        <label>{t("home.icon")} <input type="file" accept="image/png,image/jpeg,image/webp"
          onChange={async e => {
            const file = e.target.files[0];
            if (!file) return;
            try {
              const icon = await fallbackIcon(file);
              if (latest.current === key) replace({ ...key, icon });
            } catch { setError(t("apps.failed")); }
          }} /></label>
        <AppPicker key={JSON.stringify([path,page,slot])} pages={pages}
          onPick={app => app.icon ? replace({ ...key, icon: app.icon }) : setError(t("apps.failed"))} />
        {key.icon && <button className="btn" onClick={() => replace({ ...key, icon: undefined })}>{t("home.resetIcon")}</button>}
        <span>{t("bin.scope", deletionScope(key))}</span>
        <button type="button" className="btn btn-danger" onClick={() => {
          onTrash(trashFolder(pages, trash, path, page, slot));
          select(slot);
        }}>{t("bin.delete")}</button>
      </div>}
      <FolderTrash {...{ saved, trash, pages, assignments, emptied }} onChange={onTrash} />
    </section>
  );
}
export { newFolder };
