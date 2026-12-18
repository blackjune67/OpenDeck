import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { uploadWideGif, useWideGif, wideGifKey } from "../../../shared/deck/wideGif.js";

export const GIF = "gif";

const kb = (bytes) => Math.round(bytes / 1024);

// Why the server refused a file, in the user's words.
export function gifError(t, error) {
  const vars = {
    width: error.width, height: error.height,
    kb: error.average_bytes ? kb(error.average_bytes) : "",
  };
  const key = `gif.error.${error.error}`;
  const text = t(key, vars);
  return text === key ? t("gif.error.other") : text;
}

// Upload state shared by the GIF card (which opens the file dialog) and the notes below.
// A cancelled dialog changes nothing; a refused file is not saved and changes nothing.
export function useGifUpload(profileId, enabled, onChoose) {
  const qc = useQueryClient();
  const { data } = useWideGif(profileId, enabled);
  const saved = data && !data.error ? data : null;
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState(null);
  const pick = async (e) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setBusy(true);
    setError(null);
    try {
      const { ok, body } = await uploadWideGif(profileId, file);
      if (!ok) return setError(body);
      qc.setQueryData(wideGifKey(profileId), body);
      onChoose(GIF);
    } catch {
      setError({ error: "other" });
    } finally {
      setBusy(false);
    }
  };
  return { data, saved, busy, error, pick };
}

// The GIF card among the clock faces: the profile's first frame as the deck shows it.
// A click (or Enter/Space) chooses a kept GIF that is not chosen yet; on the chosen GIF it
// opens the file dialog to replace it; with no usable GIF it opens the dialog to upload one.
// An uploaded GIF becomes the face. The size and limits appear as a tooltip on hover or focus.
export function GifFace({ upload, checked, onChoose }) {
  const t = useT();
  const tip = React.useId();
  const file = React.useRef(null);
  const { saved, busy, pick } = upload;
  const choosing = !!saved && !checked;
  // The card's click reaches the file input first: choose instead of opening the dialog.
  const open = (e) => {
    if (!choosing) return;
    e.preventDefault();
    onChoose(GIF);
  };
  const action = choosing ? "gif.choose" : saved ? "gif.replace" : "gif.upload";
  return (
    <label className={`clock-choice gif-face${saved ? "" : " is-empty"}${checked ? " is-checked" : ""}`}>
      {/* First labelable child: a click anywhere on the card opens the dialog. */}
      <input ref={file} type="file" className="visually-hidden" accept="image/gif" disabled={busy}
             aria-label={`${t("clock.gif")} · ${t(action)}`}
             aria-describedby={tip} onClick={open} onChange={pick} />
      {saved
        ? <img src={saved.preview} width="458" height="196" alt="" />
        : <span className="gif-placeholder" aria-hidden="true">GIF</span>}
      <span>
        {/* Shows the choice like the other faces; choosing happens through an upload. */}
        <input type="radio" name="clock-style" value={GIF} checked={checked} readOnly tabIndex={-1} aria-hidden="true"
               onClick={(e) => { e.preventDefault(); if (!busy) file.current?.click(); }} />
        {busy ? t("gif.uploading") : t("clock.gif")}
      </span>
      <span role="tooltip" id={tip} className="gif-tip">
        {saved && <strong>{t(choosing ? "gif.tipChoose" : "gif.tipReplace")}</strong>}
        <span>{t("gif.recommended")}</span>
        <span>{t("gif.limits")}</span>
        <span>{t("gif.keptNow")}</span>
      </span>
    </label>
  );
}

// What must stay in view under the faces: the saved GIF's facts, slow playback, refusals and
// a file the deck could not play.
export function GifNotes({ upload, profileId, chosen, deviceState }) {
  const t = useT();
  const { data, saved, error } = upload;
  const problem = chosen && deviceState?.profile === profileId && ["missing", "broken"].includes(deviceState.state)
    ? t(`gif.device.${deviceState.state}`) : null;
  const slow = saved?.speed === "slow";
  if (!saved && !data?.error && !error && !problem) return null;
  return (
    <div className="gif-upload">
      {saved && <span className="gif-facts">{t("gif.facts", { frames: saved.frames, seconds: (saved.loop_ms / 1000).toFixed(1) })}</span>}
      {slow && <p className="gif-slow" role="status"><Icon name="alert" />{t("gif.slow", { fps: saved.fps })}</p>}
      {data?.error && <p className="error-text" role="alert">{t("gif.savedBroken")}</p>}
      {error && <p className="error-text" role="alert">{gifError(t, error)}</p>}
      {problem && <p className="error-text" role="alert">{problem}</p>}
    </div>
  );
}
