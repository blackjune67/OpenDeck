import React from "react";
import { IDENTITY, WIDE_KEY } from "../../../domain/deckSlots.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { Select } from "../../../shared/ui/Select.jsx";
import AppPicker, { useMissingApps } from "../app-picker/AppPicker.jsx";
import { actionName, screenLabel, slotName } from "../../../shared/deck/slotLabels.js";
import HoldPicker from "./HoldPicker.jsx";
import { ActionPicker } from "./ActionPicker.jsx";
import { RotatePicker } from "./Knob.jsx";
import { GIF, GifFace, GifNotes, useGifUpload } from "./WideGif.jsx";

function ClockPicker({ styles, value, onChange, profileId, gifState }) {
  const t = useT();
  const current = styles.includes(value) ? value : styles[0];
  // The drawn faces have gallery pictures; a GIF is the profile's own upload.
  const faces = styles.filter(style => style !== GIF);
  const gif = styles.includes(GIF) && !!profileId;
  const upload = useGifUpload(profileId, gif, onChange);
  return (
    <fieldset className="clock-picker">
      <legend>{t("clock.design")}</legend>
      <div className="clock-faces">
        {faces.map(style => (
          <label key={style} className="clock-choice">
            <img src={`api/clocks/${t.lang}/${style}.png`} width="458" height="196" alt="" />
            <span>
              <input type="radio" name="clock-style" value={style} checked={style === current}
                     onChange={() => onChange(style)} />
              {t(`clock.${style}`)}
            </span>
          </label>
        ))}
        {gif && <GifFace upload={upload} checked={current === GIF} onChoose={onChange} />}
      </div>
      {gif && <GifNotes upload={upload} profileId={profileId} chosen={current === GIF} deviceState={gifState} />}
      <p>{t("clock.hint")}</p>
    </fieldset>
  );
}

const HOLD_DEFAULTS = { "btn:11": "press.brightnessDefault", "btn:13": "press.wideDefault" };

export default function Inspector({ selected, view, deck, cover, onChange, onHold, onChangeMany, onSelect, screen, onInteraction, onSwap, canDrop, clockStyle, onClockChange, profileId }) {
  const t = useT();
  const swapId = React.useId();
  const [kind, idx] = selected.split(":");
  const shared = kind === "phys" || kind === "knob";
  const slots = kind === "knob" ? [`knob:${idx}:rotate`, `knob:${idx}:press`] : [selected];
  const holdDefault = !view.assignments[selected] && HOLD_DEFAULTS[selected];
  const title = kind === "knob" ? t("slot.knob", { n: Number(idx) + 1 }) : slotName(selected, t);
  const app = view.assignments[selected]?.type === "app" ? view.assignments[selected] : null;
  const missing = useMissingApps([app]);
  const valueOf = (slot) => (shared ? view.global[slot] : view.assignments[slot]);
  return (
    <aside className="card inspector" aria-label={t("profiles.selectedInput")}>
      <div className="inspector-head">
        <h2 className="inspector-title">{title}</h2>
        <span className="inspector-scope">{t(shared ? "profiles.scopeProfile" : Number(idx) >= 10 ? "profiles.scopeShared" : "profiles.scopeHome")}</span>
      </div>
      {/* The installed-app button comes first; a picked app becomes the tap below. */}
      {kind === "btn" && Number(idx) < WIDE_KEY && <div className="press-app">
        {missing.includes(app?.path) && <span className="error-text">{t("apps.missing")}</span>}
        <AppPicker key={selected} onInteraction={onInteraction} app={app} pages={view.assignments} onPick={v => onChange(selected, v)} />
      </div>}
      {/* A key's tap is a section like its hold below: same rule, width and spacing. */}
      {!shared && (
        <div className="home-field press-tap">
          <span className="field-label">{t("press.tap")}</span>
          <ActionPicker slot={selected} value={valueOf(selected)} deck={deck} onChange={(v) => onChange(selected, v)} />
          {kind === "btn" && Number(idx) !== WIDE_KEY && !actionName(valueOf(selected), deck, t) && (
            <div className="page-default">
              <p>
                {t("profiles.pageDefault")}
                {screen?.page != null && (screenLabel(screen, selected)
                  ? <> · {t("profiles.nowShowing", { label: screenLabel(screen, selected), page: screen.page_name || screen.page })}</>
                  : <> · {t("profiles.onPage", { page: screen.page_name || screen.page })}</>)}
              </p>
              <p className="muted">{t("profiles.pageDefaultNote")}</p>
            </div>
          )}
        </div>
      )}
      {shared && slots.map((slot) => (
        <div key={slot} className={`assign${slots.length > 1 && slot === selected ? " is-selected" : ""}`}>
          {slots.length > 1 && (
            <button type="button" className="assign-label" onClick={() => onSelect(slot)}>
              {t(`partTitle.${slot.split(":")[2]}`)}
            </button>
          )}
          {slot.endsWith(":rotate")
            ? <>
                <RotatePicker k={Number(idx)} view={view} deck={deck} onChangeMany={onChangeMany} />
                <span className="rotate-hint">{t("rotate.hint")}</span>
              </>
            : <ActionPicker slot={slot} value={valueOf(slot)} deck={deck} onChange={(v) => onChange(slot, v)} />}
        </div>
      ))}
      {!shared && onHold && <HoldPicker slot={selected} value={view.holds?.[selected]} deck={deck}
        defaultLabel={holdDefault ? t(holdDefault) : undefined} onChange={onHold} />}
      {cover && <p className="cover-warning" role="status"><Icon name="alert" />{cover}</p>}
      {selected === `btn:${WIDE_KEY}` && !valueOf(selected) && deck.clock_styles?.length > 0 && (
        <ClockPicker styles={deck.clock_styles} value={clockStyle} onChange={onClockChange}
                     profileId={profileId} gifState={deck.wide_gif} />
      )}
      {kind === "btn" && IDENTITY.some((j) => canDrop(Number(idx), j)) && (
        <div className="swap">
          <span id={swapId}>{t("profiles.swapWith")}</span>
          <span className="picker">
            {/* Only keys it can trade with; choosing one swaps once, the empty row does nothing. */}
            <Select labelledBy={swapId} value="" options={[
              { value: "", label: "—" },
              ...IDENTITY.filter((j) => canDrop(Number(idx), j)).map((j) => ({ value: j, label: slotName(`btn:${j}`, t) })),
            ]} onChange={(v) => v !== "" && onSwap(Number(idx), Number(v))} />
          </span>
        </div>
      )}
    </aside>
  );
}
