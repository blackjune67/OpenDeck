import { tapOf, withHold } from "../../../domain/pressActions.js";
import TransferControls from "./TransferControls.jsx";
import FolderInspector from "./FolderInspector.jsx";
import FolderTrash from "./FolderTrash.jsx";
import { deletionScope, trashFolder } from "../../../domain/folderTrash.js";
import { newId } from "../../../shared/id/newId.js";
import { containsName, isFolder as folder, reservedSlot, transferTo } from "../../../domain/folderTransfer.js";
import AppPicker, { fallbackIcon, useMissingApps } from "../app-picker/AppPicker.jsx";
import React from "react";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { Select } from "../../../shared/ui/Select.jsx";

import PageActions from "./PageActions.jsx";
import QuickSetup from "./QuickSetup.jsx";
import { blankPage, newFolder, presets } from "../../../domain/quickSetup.js";

const features = ["summary", "machines", "stocks", ...presets["미디어"]];
const NAV_ICONS = {
  up: "arrowUp", home: "home", page_prev: "chevronLeft", page_next: "chevronRight",
  // Media keys show the symbol the deck draws for them.
  media_previous: "mediaPrevious", media_play_pause: "mediaPlayPause", media_next: "mediaNext", media_mute: "mediaMute",
};

function FolderIcon({ item }) {
  return <span className="folder-preview" aria-hidden="true">
    {item.icon ? <img draggable={false} width="36" height="36" alt="" src={"data:image/png;base64," + item.icon} /> :
    <svg width="32" height="28" viewBox="0 0 32 28">
      <path d="M2 6Q2 3 5 3H13L17 7H27Q30 7 30 10V22Q30 25 27 25H5Q2 25 2 22Z"
            stroke="white" strokeWidth="2" fill={item.color || "#7aa2f7"} />
    </svg>}
  </span>;
}

// What a profile key hides on this home slot, as a sentence, or null when the slot is empty.
// The hidden folder or app stays saved; it shows again once the profile key is cleared.
function hiddenText(item, t) {
  if (!item) return null;
  if (folder(item)) return t("home.hiddenFolder", { name: item.name });
  if (item.type === "app") return t("home.hiddenApp", { name: item.name });
  return t("home.hiddenItem", { name: t("home." + item) });
}

// One home-screen key as the device would show it: picture or symbol on top, name below.
function SlotFace({ item, reservedLabel, missing, actionLabel, t }) {
  if (reservedLabel !== undefined) {
    const hidden = hiddenText(item, t);
    return <>
      <span className="home-key-face"><Icon name="lock" /></span>
      <span className="home-key-label">{reservedLabel}</span>
      <span className="home-key-flag">{t("home.reservedShort")}</span>
      {hidden && <span className="home-key-hidden" title={hidden}>
        <Icon name={folder(item) ? "folder" : "image"} />{folder(item) || item.type === "app" ? item.name : t("home." + item)}
      </span>}
    </>;
  }
  if (item?.type === "app") return <>
    <span className="home-key-face">
      {item.icon ? <img draggable={false} width="36" height="36" alt="" src={"data:image/png;base64," + item.icon} />
                 : <Icon name="image" />}
    </span>
    <span className="home-key-label" title={item.path}>{item.name}</span>
    {missing && <strong className="home-key-flag is-error">{t("apps.missing")}</strong>}
  </>;
  if (folder(item)) return <>
    <span className="home-key-face"><FolderIcon item={item} /></span>
    <span className="home-key-label">{item.name}</span>
  </>;
  if (item) return <>
    <span className="home-key-face">{NAV_ICONS[item] ? <Icon name={NAV_ICONS[item]} /> : actionLabel?.(item) && <Icon name="zap" />}</span>
    <span className="home-key-label">{actionLabel?.(item) ?? t("home." + item)}</span>
  </>;
  return <>
    <span className="home-key-face"><Icon name="plus" /></span>
    <span className="home-key-label">{t("home.empty")}</span>
  </>;
}

function Field({ label, htmlFor, children, hint }) {
  return <div className="home-field">
    {htmlFor ? <label className="field-label" htmlFor={htmlFor}>{label}</label> : <span className="field-label">{label}</span>}
    {children}
    {hint && <p className="field-hint">{hint}</p>}
  </div>;
}

// place/onPlace: the edit place ({ path, page, slot }) owned by the profile screen. Without
// them the editor keeps its own place (tests and standalone use). slot is null when the
// selection is not one of keys 1–10. onInspect only selects. onInteraction holds the
// target temporarily, while onBegin starts an edit such as renaming a folder.
// The device editor fills in what this part does not own: `bottom` (keys 11–14 under the
// grid), `below` (the D200X buttons and knobs, notes), `panel` (the inspector for a
// selection other than keys 1–10) and `slotActions(i, set)` (the device action of a slot; `set`
// writes a layout value into it). `actionLabel(item)` names a device action held by a layout
// slot (format 2), and is null for anything else.
export default function FolderEditor({ timing, pages, pageEdit, place, onPlace, onInspect, onBegin, onInteraction, assignments, extraInputs, assignmentLabel, onChange, quickPages, saved = [], trash = [], emptied = [], onTrash, bottom, below, panel, slotActions, actionLabel, tapPicker, holdPicker, holdLabel, wideHoldUp }) {
  const t = useT();
  const dragged = React.useRef(null);
  const [dragging, setDragging] = React.useState(false);
  const ids = React.useId();
  const [inner, setInner] = React.useState({ path: [], page: 0, slot: 0 });
  const here = place ? { ...place, slot: place.slot === undefined ? 0 : place.slot } : inner;
  const { path, page, slot } = here;
  const move = (next) => (place ? onPlace(next) : setInner(next));
  const [name, setName] = React.useState("");
  const [error, setError] = React.useState("");
  const [over, setOver] = React.useState(null); // drop highlight
  // "Move or duplicate" on a folder: open only for the place it was opened at, so another
  // slot, page, folder or profile starts closed. A transfer that succeeds bumps `moved`,
  // which closes it and forgets the destination even when a swap left a new folder here.
  const [manageAt, setManageAt] = React.useState(null);
  const [moved, setMoved] = React.useState(0);
  const grid = React.useRef(null);
  const focusAfterTransfer = React.useRef(false);
  React.useLayoutEffect(() => {
    if (focusAfterTransfer.current) grid.current?.querySelector('[aria-pressed="true"]')?.focus();
    focusAfterTransfer.current = false;
  }, [moved]);
  const placeKey = JSON.stringify([path, page, slot]);
  React.useEffect(() => setManageAt(null), [placeKey]);
  const locate = root => path.reduce((current, [p, i]) => current?.[p]?.[i]?.pages, root);
  const current = locate(pages);
  const navigate = (nextPath, nextPage, nextSlot = 0) => {
    move({ path: nextPath, page: nextPage, slot: nextSlot });
    setName("");
    setError("");
  };
  const select = i => {
    if (onInspect && i != null) onInspect(`btn:${i}`);
    else move({ path, page, slot: i });
    setName("");
    setError("");
  };
  // Discard or a remote edit can remove the folder being viewed. An owned place is
  // relocated by its owner.
  React.useEffect(() => {
    if (!place && !current?.[page]) navigate([], 0);
  }, [current, page]);
  const missing = useMissingApps(current?.[page] || []);
  const latest = React.useRef();
  latest.current = current?.[page]?.[slot];
  if (!current?.[page]) return place ? <p className="preview-empty" role="status">{t("profiles.syncingHint")}</p> : null;

  const keys = current[page];
  const key = tapOf(keys[slot]);
  const hold = keys[slot]?.long_press;
  const homeOptions = [...features, "page_prev", "page_next", "up", "home"];
  if (key === "limits" || key === "agents") homeOptions.push(key);
  const reserved = i => reservedSlot(assignments, path, page, i);
  const parent = path.slice(0, -1);
  const transfer = (to, duplicate = false, from = { path, page, slot }, focus = slot) => {
    const result = transferTo(pages, from, to, duplicate, assignments);
    if (!result) return;
    if (result.error) return setError(t(result.error));
    // A successful move can unmount the focused transfer button.
    focusAfterTransfer.current = typeof document !== "undefined" &&
      !!document.activeElement?.closest?.(".transfer-controls");
    setMoved(n => n + 1);
    onChange(result.pages);
    select(focus);
  };
  const child = i => ({ path: [...path, [page, i]] });
  const open = i => navigate([...path, [page, i]], 0);
  const canDrop = (from, i) => from && (i === undefined ||
    (!reserved(i) && (from.page !== page || from.slot !== i)));
  const dropTarget = (to, i, id) => ({
    onDragOver(e) {
      const from = dragged.current;
      if (!canDrop(from, i)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = "move";
      if (id && over !== id) setOver(id);
    },
    onDragLeave() { if (id) setOver(o => (o === id ? null : o)); },
    onDrop(e) {
      e.preventDefault();
      setOver(null);
      const from = dragged.current;
      dragged.current = null;
      setDragging(false);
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
  const writeKey = value => update(list => { list[page][slot] = value; });
  const replace = value => writeKey(withHold(value, hold));
  const editHold = holdPicker?.(slot, hold, value => writeKey(withHold(key, value)));
  const manageKey = JSON.stringify([path, page, slot, moved]);
  const submit = e => {
    e.preventDefault();
    const label = name.trim();
    if (!label) return;
    if (containsName(pages, label, key)) return setError(t("home.duplicate"));
    replace({ ...key, name: label });
  };
  const drop = id => (over === id ? " is-drop-target" : "");
  let branch = pages;
  const names = [];
  const crumbs = path.map(([p, i], depth) => {
    const child = branch[p][i];
    branch = child.pages;
    names.push(child.name);
    const label = <span key={depth}> / {child.name}</span>;
    if (depth + 1 === path.length) return label;
    const ancestor = path.slice(0, depth + 1);
    return <button key={depth} type="button" className={"transfer-crumb" + drop("crumb" + depth)}
      {...dropTarget({ path: ancestor }, undefined, "crumb" + depth)}
      onClick={() => navigate(ancestor, path[depth + 1][0])}>{label}</button>;
  });
  const where = [t("home.root"), ...names].join(" / ") + " · " + t("profiles.page") + " " + (page + 1);
  return (
    <section className="folder-editor" aria-label={t("home.sectionTitle")}>
      <QuickSetup {...{ pages, assignments, onChange, quickPages, navigate, onInteraction }} />
      <div className="home-layout">
        <div ref={timing} className="home-main">
          <div className="home-bar">
            <div className="home-crumbs">
              {path.length > 0 && <button type="button" className={"btn btn-sm transfer-up" + drop("up")}
                {...dropTarget({ path: parent }, undefined, "up")}
                onClick={() => navigate(parent, path.at(-1)[0])}><Icon name="arrowUp" />{t("home.up")}</button>}
              <strong className="home-path">
                {path.length ? <button type="button" className={"transfer-crumb" + drop("root")}
                  {...dropTarget({ path: [] }, undefined, "root")}
                  onClick={() => navigate([], path[0][0])}>{t("home.root")}</button> : t("home.root")}
                {crumbs}
              </strong>
            </div>
            <div className="home-pages" role="group" aria-label={t("profiles.page")}>
              <span className="home-pages-label">{t("profiles.page")}</span>
              {current.map((_, p) => <button key={p} type="button"
                className={"transfer-page" + drop("page" + p)}
                aria-current={p === page ? "page" : undefined}
                aria-label={t("profiles.page") + " " + (p + 1)}
                onClick={() => navigate(path, p)}
                onDragEnter={() => { if (dragged.current && p !== page) navigate(path, p); }}
                {...dropTarget({ path, page: p }, undefined, "page" + p)}>{p + 1}</button>)}
              <PageActions {...{ pages, assignments, trash, quickPages, path, page, slot, dragging, onInteraction }}
                row={keys} folderName={names.at(-1)}
                edit={pageEdit ?? {
                  apply: change => onTrash ? onTrash(change) : onChange(change.pages),
                  undo: () => onTrash ? onTrash({ pages, trash, quickPages }) : onChange(pages),
                }}
                onAdd={() => {
                  update(list => list.push(blankPage()));
                  navigate(path, current.length);
                }}
                onNavigate={(at, index, selection) => {
                  setMoved(n => n + 1);
                  setManageAt(null);
                  navigate(at, index, selection);
                }} />
            </div>
          </div>
          {/* D200 has no hardware Up: tell how the unassigned wide key leaves a folder. D200X has buttons and knobs. */}
          {path.length > 0 && !extraInputs && (wideHoldUp ?? !assignments?.["btn:13"]) &&
            <p className="home-wide-hint"><Icon name="arrowUp" />{t("home.wideHoldUp")}</p>}
          <div className="home-screen">
            <div ref={grid} className="folder-slots">
              {keys.map((entry, i) => {
                const item = tapOf(entry);
                const held = holdLabel?.(entry?.long_press);
                const locked = reserved(i);
                const kind = locked ? " is-reserved" : !entry ? " is-empty" : folder(item) ? " is-folder" : item.type === "app" ? " is-app" : "";
                return <button key={i} type="button"
                  className={"home-key" + kind + (slot === i ? " is-selected" : "") + drop("slot" + i)}
                  aria-pressed={slot === i}
                  draggable={!!entry && !locked}
                  onDragStart={e => {
                    onInteraction?.(true);
                    setDragging(true);
                    dragged.current = { path, page, slot: i };
                    e.dataTransfer.effectAllowed = "move";
                    e.dataTransfer.setData("text/plain", String(i));
                  }}
                  onDragEnd={() => { setDragging(false); dragged.current = null; setOver(null); onInteraction?.(false); }}
                  {...dropTarget(slotTarget(item, i), i, "slot" + i)}
                  onClick={() => select(i)}
                  // A double click opens a folder, as its Open button does; a click only selects.
                  onDoubleClick={() => { if (folder(item)) open(i); }}
                  title={folder(item) ? t("home.openHint", { name: item.name }) : undefined}>
                  <span className="key-num">{i + 1}</span>
                  {held && <span className="hold-badge" title={t("press.hold") + " · " + held}>
                    {item || locked ? `0.8s · ${held}` : t("press.hold")}
                  </span>}
                  {held && !item && !locked
                    ? <span className="home-key-label">{held}</span>
                    : <SlotFace item={item} t={t} missing={missing.includes(item?.path)} actionLabel={actionLabel}
                                reservedLabel={locked ? assignmentLabel?.(i) || t("action.keyOff") : undefined} />}
                </button>;
              })}
            </div>
            {bottom}
          </div>
          {below}
          <p className="transfer-hint"><Icon name="move" />{t("home.dragHint")}</p>
        </div>

        {panel != null ? panel : slot == null ? null : <aside key={moved} className="home-inspector" aria-label={t("home.slotTitle", { n: slot + 1 })}>
          <div className="inspector-head">
            <h3 className="inspector-title">{t("home.slotTitle", { n: slot + 1 })}</h3>
            <span className="inspector-scope">{where}</span>
          </div>
          {error && <p role="alert" className="error-text home-error"><Icon name="alert" />{error}</p>}
          {reserved(slot) ? <div className="page-default">
            <p>{t("home.reservedTitle", { label: assignmentLabel?.(slot) || t("action.keyOff") })}</p>
            {hiddenText(key, t) && <p className="hidden-under"><Icon name="alert" />{hiddenText(key, t)}</p>}
            {folder(key) && <button type="button" className="btn btn-sm folder-open" onClick={() => open(slot)}>
              <Icon name="folder" />{t("home.openFolder", { name: key.name })}<Icon name="chevronRight" />
            </button>}
            <p className="muted">{t.inputs("home.assigned", extraInputs)}</p>
            {slotActions?.(slot)}
            {editHold}
          </div> : <>
            {/* The installed-app button comes first; a picked app becomes the tap below. */}
            {(!key || key.type === "app") && <div className="press-app">
              {missing.includes(key?.path) && <span className="error-text">{t("apps.missing")}</span>}
              <AppPicker onInteraction={onInteraction} key={JSON.stringify([path, page, slot])} app={key} pages={pages} onPick={replace} />
            </div>}
            {folder(key)
              ? <FolderInspector item={key} ids={ids} onBegin={onBegin} onOpen={() => open(slot)}
                  name={name} onName={text => { onBegin?.(); setName(text); setError(""); }} onRename={submit}
                  onColor={color => replace({ ...key, color })}
                  onImage={async file => {
                    try {
                      const icon = await fallbackIcon(file);
                      if (latest.current === key) replace({ ...key, icon });
                    } catch { setError(t("apps.failed")); }
                  }}
                  onResetIcon={() => replace({ ...key, icon: undefined })}
                  appIcon={<AppPicker onInteraction={onInteraction} key={JSON.stringify([path, page, slot])} pages={pages} label={t("home.iconFromApp")}
                    onPick={app => app.icon ? replace({ ...key, icon: app.icon }) : setError(t("apps.failed"))} />}
                  hold={editHold}
                  transfer={<TransferControls key={manageKey} {...{ pages, assignments, path, page, slot, transfer, onBegin, onInteraction }} />}
                  manage={manageAt === manageKey} onManage={isOpen => setManageAt(isOpen ? manageKey : null)}
                  scope={deletionScope(key)}
                  onTrash={() => { setManageAt(null); onTrash(trashFolder(pages, trash, path, page, slot, newId)); select(slot); }} />
              : <Field label={t(holdPicker ? "press.tap" : "home.function")} htmlFor={tapPicker ? undefined : ids + "fn"}
                       hint={key === "summary" || key === "limits" ? t("home.summaryHint") : undefined}>
                  {tapPicker ? tapPicker(slot, key, replace, homeOptions) : <span className="picker">
                    <Select id={ids + "fn"} value={key?.type === "app" ? "app" : key} onChange={replace} options={[
                      ...(key?.type === "app" ? [{ value: "app", label: key.name }] : []),
                      ...(actionLabel?.(key) ? [{ value: key, label: actionLabel(key) }] : []),
                      { value: "", label: t("home.emptyOption") },
                      ...homeOptions.map(id => ({ value: id, label: t("home." + id) })),
                    ]} />
                  </span>}
                </Field>}
            {(!key || actionLabel?.(key)) && slotActions?.(slot, replace)}
            {!folder(key) && editHold}

            {keys[slot] && !folder(key) && <Field label={t("home.moveTitle")}>
              <TransferControls key={placeKey}
                {...{ pages, assignments, path, page, slot, transfer, onBegin, onInteraction }} />
            </Field>}

          </>}
        </aside>}
      </div>
      <FolderTrash {...{ saved, trash, pages, assignments, emptied }} onChange={onTrash} />
    </section>
  );
}
export { newFolder };
