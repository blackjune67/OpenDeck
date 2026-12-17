import React from "react";
import { IDENTITY, NONE, WIDE_KEY } from "../../../domain/deckSlots.js";
import { isFolder, transferKey } from "../../../domain/folderTransfer.js";
import { canDrop, coveredSlots, draftBase, movable, setSlot, setSlots, swapKeys } from "../../../domain/profileDraft.js";
import { coverText } from "../coverText.js";
import { blockedFolder } from "../../../domain/navigation.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { actionName, screenLabel, slotName } from "../../../shared/deck/slotLabels.js";
import ScreenPreview from "../../../shared/deck/ScreenPreview.jsx";
import { Cap } from "./Cap.jsx";
import Inspector from "./Inspector.jsx";
import { Knob } from "./Knob.jsx";

// "Home 〉 Dev · page 2": where a home location is, for headings and the inspector.
export const placeText = (place, t) =>
  [t("home.root"), ...place.names].join(" 〉 ") + (place.pageCount > 1 ? ` · ${t("profiles.onPage", { page: place.page + 1 })}` : "");

// What a home slot holds, as a short name.
function itemName(item, t) {
  if (!item) return t("home.empty");
  if (typeof item === "string") return t("home." + item);
  return item.name;
}

// The key inspector for a home location other than the first home page. The keys are shown
// as the deck drew them; editing opens the home editor at the same folder and page.
function PlaceInspector({ place, selected, screen, onEditPlace }) {
  const t = useT();
  const i = Number(selected.split(":")[1]);
  const where = placeText(place, t);
  const shared = i >= 10;
  return (
    <aside className="card inspector place-keys">
      <h2 className="inspector-title">{t("profiles.placeKey", { n: i + 1, place: where })}</h2>
      <p className="place-scope">{t(shared ? "profiles.placeShared" : "profiles.placeOnly")}</p>
      <p><span className="muted">{t("profiles.placeNow")}</span> {shared ? screenLabel(screen, selected) || t("profiles.pageDefault") : itemName(place.row[i], t)}</p>
      {!shared && (
        <button type="button" className="btn btn-primary" onClick={() => onEditPlace(place, i)}>
          <Icon name="pencil" />{t("profiles.editHere")}
        </button>
      )}
    </aside>
  );
}

// The keys · buttons · knobs tab. It edits the page's shared draft through onDraft;
// drag state and broken-icon tracking are screen state and stay here.
// mode and place come from displayContext (domain/deckView.js).
// The keys of a home location as stored in the draft, read only, when the deck is elsewhere.
function PlaceKeys({ place, selected, onSelect }) {
  const t = useT();
  return (
    <div className="preview-keys">
      {IDENTITY.map((i) => {
        const slot = `btn:${i}`;
        const label = i < 10 ? (place.row[i] ? itemName(place.row[i], t) : "") : t("profiles.pageDefault");
        return (
          <button key={i} type="button" className={`preview-key is-text is-pickable${i === WIDE_KEY ? " is-wide" : ""}${selected === slot ? " is-selected" : ""}`}
                  aria-label={`${slotName(slot, t)}${label ? ` · ${label}` : ""}`} aria-pressed={selected === slot} onClick={() => onSelect(slot)}>
            {label && <span className="preview-key-name" title={label}>{label}</span>}
          </button>
        );
      })}
    </div>
  );
}

// pinned: the editor stays on this place while the deck moves; deckAway: the deck is elsewhere now.
// onBegin: an interaction starts without a change yet (a drag).
export default function DeckInputsTab({ deck, screen, place, profile, draft, view, mode, pinned, deckAway, onEditHome, onEditPlace, syncFailed, onRetry, selected, onSelect, onBegin, onDraft, onNotice }) {
  const onHome = mode === "home" || mode === "editHome";
  const t = useT();
  const [drag, setDrag] = React.useState(null); // { from, over }
  const [brokenIcons, setBrokenIcons] = React.useState({}); // 못 받은 그림 주소 → 글자 칸으로
  const extra = deck.model.extra_inputs;
  const sel = !extra && !selected.startsWith("btn:") ? "btn:0" : selected;
  const pages = view.pages || profile.home_pages;
  const home = pages[0];
  const ctx = { view, onHome, home, pages };
  const iconMap = view.iconMap ?? IDENTITY;
  const drop = (a, b) => canDrop(ctx, a, b);
  const base = () => draftBase(draft, profile);

  const swap = (a, b) => {
    const next = swapKeys(base(), ctx, a, b);
    if (!next) return;
    onDraft(next);
    onSelect(`btn:${b}`);
  };
  const dropKey = (from, to) => {
    if (!drop(from, to)) return;
    if (isFolder(home[to]) && !view.assignments[`btn:${to}`]) {
      if (view.assignments[`btn:${from}`]) return onNotice(t.inputs("home.assigned", extra));
      const result = transferKey(pages, [], 0, from, to);
      if (result?.error) return onNotice(t(result.error));
      if (result) onDraft({ ...view, pages: result.pages });
      return;
    }
    swap(from, to);
  };
  const endDrag = () => setDrag(null);

  const keyButton = (i) => {
    const slot = `btn:${i}`;
    const from = iconMap[i]; // 저장 전 미리보기: 옮겨 온 키의 그림을 보여 준다
    const off = view.assignments[slot] === NONE;
    const assigned = off ? t("action.keyOff") : actionName(view.assignments[slot], deck, t);
    const shortcut = i < 10;
    const label = assigned || (shortcut ? home[i]?.name || (home[i] && t("home." + home[i])) : screenLabel(screen, `btn:${from}`)) || t("profiles.pageDefault");
    // 장치가 지금 이 칸에 보여 주는 그림 (칸 내용이 바뀔 때만 rev 가 바뀌어 다시 받는다)
    const k = screen?.keys?.find((x) => x.slot === `btn:${from}`);
    const appIcon = view.assignments[slot]?.icon || (shortcut && !assigned && home[i]?.type === "app" && home[i].icon);
    const src = appIcon ? "data:image/png;base64," + appIcon : (!shortcut || k?.title === label) && k?.icon ? `api/deck/screen/icon/${from}.png?rev=${k.rev}` : null;
    const icon = src && !brokenIcons[src];
    const canMove = movable(ctx, i);
    const dropOk = drag && drop(drag.from, i);
    return (
      <button key={slot} type="button"
              className={`key${i === WIDE_KEY ? " is-wide" : ""}${sel === slot ? " is-selected" : ""}${icon ? " has-icon" : ""}${canMove ? " is-movable" : ""}${drag?.from === i ? " is-dragging" : ""}${drag && drag.over === i && dropOk ? " is-drop-target" : ""}${drag && !dropOk && drag.from !== i ? " is-drop-blocked" : ""}`}
              aria-label={`${slotName(slot, t)} · ${label}`} aria-pressed={sel === slot} onClick={() => onSelect(slot)}
              draggable={canMove}
              onDragStart={(e) => { onBegin?.(); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", String(i)); setDrag({ from: i, over: null }); }}
              onDragEnter={(e) => { if (dropOk) { e.preventDefault(); setDrag((d) => d && { ...d, over: i }); } }}
              onDragOver={(e) => { if (dropOk) { e.preventDefault(); e.dataTransfer.dropEffect = "move"; } }}
              onDragLeave={() => setDrag((d) => (d && d.over === i ? { ...d, over: null } : d))}
              onDrop={(e) => { e.preventDefault(); if (drag) dropKey(drag.from, i); endDrag(); }}
              onDragEnd={endDrag}>
        {icon && <img className="key-icon" src={src} alt="" draggable={false}
                      onError={() => setBrokenIcons((b) => ({ ...b, [src]: true }))} />}
        <span className="key-num">{i === WIDE_KEY && !icon ? t("profiles.wideShort", { n: i + 1 }) : i + 1}</span>
        {assigned
          ? off ? <span className="keycap" title={assigned}>{assigned}</span> : <Cap value={view.assignments[slot]} deck={deck} />
          : !icon && <span className="key-default" title={label}>{label}</span>}
      </button>
    );
  };

  return (
    <>
      <section className="deck-wrap" aria-label={t("profiles.inputsFor", { name: profile.name })}>
        <div className="section-label deck-heading">
          {onHome && <span>{t("profiles.homeKeys", { name: profile.name })}</span>}
          {mode === "preview" && <span className="protected-label"><Icon name="lock" />{t("profiles.previewTitle", { page: screen?.page_name || t("profiles.featureScreen") })}</span>}
          {mode === "location" && <span className="protected-label"><Icon name="folder" />{t("profiles.placeTitle", { place: placeText(place, t) })}</span>}
          {mode === "syncing" && <span className="protected-label" role="status"><Icon name="rotateCw" />{t("profiles.syncing")}</span>}
          {mode === "location" && (
            <button type="button" className="btn btn-sm btn-primary" onClick={() => onEditPlace(place, sel.startsWith("btn:") && Number(sel.split(":")[1]) < 10 ? Number(sel.split(":")[1]) : 0)}>
              <Icon name="pencil" />{t("profiles.editHere")}
            </button>
          )}
          {mode === "syncing" && (
            <button type="button" className="btn btn-sm" onClick={onRetry}><Icon name="rotateCw" />{t("profiles.syncRetry")}</button>
          )}
          {mode !== "home" && (mode !== "syncing" || syncFailed) && (
            <button type="button" className="btn btn-sm switch-deck-view" onClick={() => onEditHome(!onHome)}>
              <Icon name={onHome ? "activity" : "home"} />{t(onHome ? "profiles.showLive" : "profiles.editHome")}
            </button>
          )}
          {onHome && <span className="drag-hint"><Icon name="move" />{t("profiles.dragHintHome")}</span>}
        </div>
        <div className="deck">
          {onHome && <div className="keys">{IDENTITY.map(keyButton)}</div>}
          {mode === "preview" && (screen ? <ScreenPreview screen={screen} /> : <p className="preview-empty">{t(deckAway ? "profiles.deckAway" : "status.waiting")}</p>)}
          {mode === "location" && (screen
            ? <ScreenPreview screen={screen} selected={sel} onSelect={onSelect} />
            : <PlaceKeys place={place} selected={sel} onSelect={onSelect} />)}
          {mode === "syncing" && <p className="preview-empty" role="status">{t(syncFailed ? "profiles.syncFailed" : "profiles.syncingHint")}</p>}
          {extra && (
            <div className="extras">
              <div className="extras-group">
                <span className="extras-label">{t("profiles.buttons")}</span>
                <div className="extras-items">
                  {[0, 1].map((i) => {
                    const slot = `phys:${i}`;
                    return (
                      <button key={slot} type="button" className={`phys${sel === slot ? " is-selected" : ""}`}
                              aria-label={slotName(slot, t)} aria-pressed={sel === slot} onClick={() => onSelect(slot)}>
                        <span className="key-num">B{i + 1}</span>
                        <Cap value={view.global[slot]} deck={deck} />
                      </button>
                    );
                  })}
                </div>
              </div>
              <div className="extras-group">
                <span className="extras-label">{t("profiles.knobs")}</span>
                <div className="extras-items">
                  {[0, 1, 2].map((k) => <Knob key={k} k={k} view={view} deck={deck} selected={sel} onSelect={onSelect} />)}
                </div>
              </div>
            </div>
          )}
        </div>
        {!extra && <p className="deck-note">{t("profiles.d200xOnly")}</p>}
      </section>
      {mode === "location" && sel.startsWith("btn:") ? (
        <PlaceInspector place={place} selected={sel} screen={screen} onEditPlace={onEditPlace} />
      ) : !onHome && sel.startsWith("btn:") ? (
        <aside className="card inspector protected-keys">
          <h2 className="inspector-title">{t(mode === "syncing" ? "profiles.syncing" : "profiles.protectedTitle")}</h2>
          <p>{t(mode === "syncing" ? "profiles.syncingKeys" : "profiles.protectedHint")}</p>
          {extra && <p>{t("profiles.hardwareHint")}</p>}
        </aside>
      ) : (
        <div className="inspector-focus" onFocusCapture={() => onBegin?.()}>
        <Inspector selected={sel} view={view} deck={deck} onChange={(slot, v) => onDraft(setSlot(base(), slot, v))}
                   cover={(() => {
                     const c = coveredSlots(view.assignments, home).find((x) => `btn:${x.i}` === sel);
                     if (c) return coverText(c, t);
                     // The wide key's long press is an exit while it has no profile key; warn when covering it traps a page.
                     if (sel !== `btn:${WIDE_KEY}` || !view.assignments[sel]) return null;
                     const pages = view.pages || profile.home_pages;
                     const { [sel]: _, ...uncovered } = view.assignments;
                     const trap = blockedFolder(pages, view.assignments, view.global, extra);
                     return trap && !blockedFolder(pages, uncovered, view.global, extra) ? t("cover.wideExit", trap) : null;
                   })()}
                 clockStyle={view.clockStyle ?? profile.clock_style}
                 onClockChange={clockStyle => onDraft({ ...base(), clockStyle })}
                 onChangeMany={(updates) => onDraft(setSlots(base(), updates))} onSelect={onSelect} screen={screen}
                 onSwap={swap} canDrop={drop} />
        </div>
      )}
    </>
  );
}
