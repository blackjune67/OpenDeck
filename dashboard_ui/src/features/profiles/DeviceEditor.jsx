import React from "react";
import { useDisplayTiming } from "../../shared/deck/useDisplayTiming.js";
import { NONE, WIDE_KEY } from "../../domain/deckSlots.js";
import { LAYOUT_FORMAT, crossScope, isLayoutAction, layoutFormat, offersActions, sharedSwap, slotScope, swapShared } from "../../domain/deviceEditor.js";
import { coveredSlots, draftBase, setSlot, setSlots } from "../../domain/profileDraft.js";
import { blockedFolder } from "../../domain/navigation.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { actionName, screenLabel, slotName } from "../../shared/deck/slotLabels.js";
import ScreenPreview from "../../shared/deck/ScreenPreview.jsx";
import { setHold, wideHoldUp } from "../../domain/pressActions.js";
import HoldPicker from "./deck-inputs/HoldPicker.jsx";
import { ActionPicker } from "./deck-inputs/ActionPicker.jsx";
import { Cap } from "./deck-inputs/Cap.jsx";
import Inspector from "./deck-inputs/Inspector.jsx";
import { Knob } from "./deck-inputs/Knob.jsx";
import FolderEditor from "./home-editor/FolderEditor.jsx";
import { coverText } from "./coverText.js";
import { GIF } from "./deck-inputs/WideGif.jsx";
import { useWideGif } from "../../shared/deck/wideGif.js";

const SHARED = [10, 11, 12, WIDE_KEY];

// The D200X buttons and knobs. Never rendered unless the deck reports extra_inputs === true.
function Extras({ view, deck, selected, onSelect }) {
  const t = useT();
  return (
    <div className="extras">
      <div className="extras-group">
        <span className="extras-label">{t("profiles.buttons")}</span>
        <div className="extras-items">
          {[0, 1].map((i) => {
            const slot = `phys:${i}`;
            // A round button, like the deck's; its name and function sit under it, as a knob's do.
            return (
              <div key={slot} className="phys-input">
                <span className="phys-face">
                  <button type="button" className={`phys${selected === slot ? " is-selected" : ""}`}
                          aria-label={slotName(slot, t)} aria-pressed={selected === slot} onClick={() => onSelect(slot)} />
                </span>
                <span className="knob-name">B{i + 1}</span>
                <span className="knob-caps"><Cap value={view.global[slot]} deck={deck} /></span>
              </div>
            );
          })}
        </div>
      </div>
      <div className="extras-group">
        <span className="extras-label">{t("profiles.knobs")}</span>
        <div className="extras-items">
          {[0, 1, 2].map((k) => <Knob key={k} k={k} view={view} deck={deck} selected={selected} onSelect={onSelect} />)}
        </div>
      </div>
    </div>
  );
}

// The profile's one editor, shaped like the deck. Home and folders: the folder editor's grid
// for keys 1–10, the shared keys 11–14 under it, the D200X inputs below, and one inspector
// for whatever is selected. Feature screens: the deck's picture, locked, with the inputs.
// display: { mode: "home" | "location" | "preview" | "syncing", screen } (ProfilesPage).
export default function DeviceEditor({
  deck, profile, draft, view, saving, revision, display, place, selected, extraInputs, deckAway, syncFailed,
  onRetry, onEditHome, onPlace, onSelect, onBegin, onInteraction, onDraft,
}) {
  const t = useT();
  const [drag, setDrag] = React.useState(null); // { from, over } among keys 11–14
  const [broken, setBroken] = React.useState({}); // screen pictures that failed: show the name
  const [refused, setRefused] = React.useState(false); // a key 1–10 is being dragged onto 11–14
  const extra = extraInputs === true;
  // Format 2: keys 1–10 are only the layout, and any slot of any page may hold an action.
  const inLayout = layoutFormat(deck) >= LAYOUT_FORMAT;
  const pages = view.pages || profile.home_pages;
  const sel = !extra && !selected.startsWith("btn:") ? "btn:0" : selected;
  const scope = slotScope(sel, place, extra, view.assignments);
  const base = () => draftBase(draft, profile);
  const editing = display.mode === "home" || display.mode === "location";
  const screen = display.screen;
  const timing = useDisplayTiming(editing && place.follow ? screen : null);
  const wideStyle = view.clockStyle ?? profile.clock_style;
  const { data: gif } = useWideGif(profile.id, wideStyle === GIF);

  const swap = (a, b) => {
    const next = swapShared(base(), a, b);
    if (!next) return;
    onDraft(next);
    onSelect(`btn:${b}`);
  };
  // The wide key's long press leaves a folder while it has no profile key; warn when covering it traps a page.
  const wideCover = () => {
    if (sel !== `btn:${WIDE_KEY}` || wideHoldUp(view.assignments, view.holds)) return null;
    const { [sel]: _, ...uncovered } = view.assignments;
    const trap = blockedFolder(pages, view.assignments, view.global, extra, view.holds);
    return trap && !blockedFolder(pages, uncovered, view.global, extra) ? t("cover.wideExit", trap) : null;
  };
  const inspector = (
    <div className="inspector-focus">
      <Inspector selected={sel} view={view} deck={deck} onChange={(slot, v) => onDraft(setSlot(base(), slot, v))}
                 onHold={(action) => onDraft(setHold(base(), sel, action))} cover={wideCover()}
                 clockStyle={view.clockStyle ?? profile.clock_style}
                 profileId={profile.id}
                 onClockChange={(clockStyle) => onDraft({ ...base(), clockStyle })}
                 onChangeMany={(updates) => onDraft(setSlots(base(), updates))} onSelect={onSelect} screen={screen} onInteraction={onInteraction}
                 onSwap={swap} canDrop={(a, b) => sharedSwap(view.assignments, a, b, view.holds)} />
    </div>
  );

  // Keys 11–14: the same on the profile's home and every folder.
  const sharedKey = (i) => {
    const slot = `btn:${i}`;
    const value = view.assignments[slot];
    const hold = actionName(view.holds?.[slot], deck, t);
    const off = value === NONE;
    const assigned = off ? t("action.keyOff") : actionName(value, deck, t);
    // The deck's own picture, only while it still shows what is saved for this key.
    const k = screen?.keys?.find((x) => x.slot === slot);
    const unchanged = JSON.stringify(value) === JSON.stringify(profile.assignments[slot]);
    const liveIcon = unchanged && !assigned && k?.icon ? `api/deck/screen/icon/${i}.png?rev=${k.rev}` : null;
    const style = view.clockStyle ?? profile.clock_style ?? deck.clock_styles?.[0];
    // A GIF previews its first frame as the deck shows it; drawn faces use the gallery.
    const facePicture = style === GIF ? (gif && !gif.error ? gif.preview : null) : `api/clocks/${t.lang}/${style}.png`;
    const preview = i === WIDE_KEY && !value && deck.clock_styles?.includes(style)
      && (!liveIcon || broken[liveIcon] || (view.clockStyle && view.clockStyle !== (profile.clock_style ?? "classic")));
    const label = preview ? t("clock.preview") : assigned || screenLabel(screen, slot) || t("profiles.pageDefault");
    const src = value?.icon ? "data:image/png;base64," + value.icon
      : preview ? facePicture : liveIcon;
    const icon = src && !broken[src];
    const canMove = SHARED.some((j) => sharedSwap(view.assignments, i, j, view.holds));
    const ok = drag && sharedSwap(view.assignments, drag.from, i, view.holds);
    return (
      <button key={slot} type="button"
              className={`key is-shared${i === WIDE_KEY ? " is-wide" : ""}${sel === slot ? " is-selected" : ""}${icon ? " has-icon" : ""}${canMove ? " is-movable" : ""}${drag?.from === i ? " is-dragging" : ""}${drag && drag.over === i && ok ? " is-drop-target" : ""}${drag && !ok && drag.from !== i ? " is-drop-blocked" : ""}`}
              aria-label={`${slotName(slot, t)} · ${label}`} aria-pressed={sel === slot} onClick={() => onSelect(slot)}
              draggable={canMove}
              onDragStart={(e) => { onInteraction(true); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("application/x-opendeck-shared", String(i)); setDrag({ from: i, over: null }); }}
              onDragEnter={(e) => { if (ok) { e.preventDefault(); setDrag((d) => d && { ...d, over: i }); } }}
              onDragOver={(e) => {
                if (ok) { e.preventDefault(); e.dataTransfer.dropEffect = "move"; return; }
                // A key 1–10 dragged here: say why it cannot land (below the grid).
                if (!drag && !refused) setRefused(true);
              }}
              onDragLeave={() => { setRefused(false); setDrag((d) => (d && d.over === i ? { ...d, over: null } : d)); }}
              onDrop={(e) => { e.preventDefault(); setRefused(false); if (drag && !crossScope(drag.from, i)) swap(drag.from, i); setDrag(null); }}
              onDragEnd={() => { setDrag(null); onInteraction(false); }}>
        {icon && <img className="key-icon" src={src} alt="" draggable={false} onError={() => setBroken((b) => ({ ...b, [src]: true }))} />}
        <span className="key-num">{preview ? `${i + 1} · ${label}` : i === WIDE_KEY && !icon ? t("profiles.wideShort", { n: i + 1 }) : i + 1}</span>
        {hold && <span className="hold-badge" title={t("press.hold") + " · " + hold}>0.8s · {hold}</span>}
        {assigned
          ? off ? <span className="keycap" title={assigned}>{assigned}</span> : <Cap value={value} deck={deck} />
          : !icon && <span className="key-default" title={label}>{label}</span>}
      </button>
    );
  };
  const inputs = extra
    ? <Extras view={view} deck={deck} selected={sel} onSelect={onSelect} />
    : <p className="deck-note">{t("profiles.d200xOnly")}</p>;

  // A layout slot has one tap, whether it opens a feature or runs a device action.
  const layoutTap = (i, value, change, homeOptions) => (
    <span className="slot-action">
      <ActionPicker slot={`btn:${i}`} layout label={t("press.tap")} value={value} deck={deck}
                    homeOptions={homeOptions} onChange={change} />
    </span>
  );

  // The old fixed-key format: a device action on a first-home slot (the migration moves it into the layout).
  const slotActions = (i) => {
    const slot = `btn:${i}`;
    if (!offersActions((pages[0] || [])[i], view.assignments, place, i)) return null;
    const covered = coveredSlots(view.assignments, pages[0]).find((c) => c.i === i);
    return (
      <div className="home-field slot-action">
        <span className="field-label">{t("home.deviceAction")}</span>
        <ActionPicker slot={slot} value={view.assignments[slot]} deck={deck} onChange={(v) => onDraft(setSlot(base(), slot, v))} />
        <p className="field-hint">{t(view.assignments[slot] ? "home.deviceActionClear" : "home.deviceActionHint")}</p>
        {covered && <p className="cover-warning" role="status"><Icon name="alert" />{coverText(covered, t)}</p>}
      </div>
    );
  };

  if (editing) {
    const homeSlot = scope.kind === "slot" ? Number(sel.split(":")[1]) : null;
    return (
      <FolderEditor timing={timing} pages={pages} assignments={view.assignments} extraInputs={extra}
                    place={{ path: place.path, page: place.page, slot: homeSlot }}
                    onPlace={onPlace} onBegin={onBegin} onInteraction={onInteraction} onInspect={onSelect}
                    assignmentLabel={(i) => actionName(view.assignments[`btn:${i}`], deck, t)}
                    saved={profile.folder_trash || []} trash={view.trash ?? profile.folder_trash ?? []}
                    emptied={view.emptied || []} onTrash={(change) => onDraft({ ...view, ...change })}
                    quickPages={view.quickPages}
                    pageEdit={{
                      draft, revision, readOnly: layoutFormat(deck) > LAYOUT_FORMAT,
                      busy: saving || !!drag,
                      apply: change => onDraft({ ...view, ...change }), undo: () => onDraft(draft),
                    }}
                    onChange={(next, created) => onDraft({
                      ...view, pages: next,
                      quickPages: created ? [...(view.quickPages || []), created] : view.quickPages,
                    })}
                    bottom={<div className="deck-bottom" role="group" aria-label={t("profiles.sharedKeys")}>{SHARED.map(sharedKey)}</div>}
                    below={<>
                      {inputs}
                      {(refused || drag) && <p className="scope-hint is-alert" role={refused ? "alert" : undefined}>
                        <Icon name="layers" />{t("profiles.scopeDrag")}
                      </p>}
                    </>}
                    panel={homeSlot == null ? inspector : null}
                    wideHoldUp={wideHoldUp(view.assignments, view.holds)}
                    holdLabel={(id) => actionName(id, deck, t)}
                    holdPicker={(i, value, change) => <HoldPicker slot={`btn:${i}`} value={value} deck={deck} onChange={change} />}
                    tapPicker={inLayout ? layoutTap : undefined} slotActions={inLayout ? undefined : slotActions}
                    actionLabel={inLayout ? (item) => (isLayoutAction(item) ? actionName(item, deck, t) ?? item : null) : undefined} />
    );
  }

  // A feature screen or a place still syncing: the 14 keys cannot be picked, edited or dropped on.
  const preview = display.mode === "preview";
  return (
    <div className="editor">
      <section className="deck-wrap" aria-label={t("profiles.inputsFor", { name: profile.name })}>
        <div className="section-label deck-heading">
          {preview
            ? <span className="protected-label"><Icon name="lock" />{t("profiles.previewTitle", { page: screen?.page_name || t("profiles.featureScreen") })}</span>
            : <span className="protected-label" role="status"><Icon name="rotateCw" />{t("profiles.syncing")}</span>}
          {!preview && <button type="button" className="btn btn-sm" onClick={onRetry}><Icon name="rotateCw" />{t("profiles.syncRetry")}</button>}
          {(preview || syncFailed) && (
            <button type="button" className="btn btn-sm switch-deck-view" onClick={onEditHome}>
              <Icon name="home" />{t("profiles.editHome")}
            </button>
          )}
        </div>
        <div className="deck">
          {preview
            ? (screen ? <ScreenPreview screen={screen} /> : <p className="preview-empty">{t(deckAway ? "profiles.deckAway" : "status.waiting")}</p>)
            : <p className="preview-empty" role="status">{t(syncFailed ? "profiles.syncFailed" : "profiles.syncingHint")}</p>}
          {extra && <Extras view={view} deck={deck} selected={sel} onSelect={onSelect} />}
        </div>
        {!extra && <p className="deck-note">{t("profiles.d200xOnly")}</p>}
      </section>
      {sel.startsWith("btn:") ? (
        <aside className="card inspector protected-keys">
          <h2 className="inspector-title">{t(preview ? "profiles.protectedTitle" : "profiles.syncing")}</h2>
          <p>{t(preview ? "profiles.protectedHint" : "profiles.syncingKeys")}</p>
          {extra && <p>{t("profiles.hardwareHint")}</p>}
        </aside>
      ) : inspector}
    </div>
  );
}
