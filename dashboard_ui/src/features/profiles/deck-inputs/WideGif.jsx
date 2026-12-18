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

// The GIF card among the clock faces: the profile's first frame as the deck shows it.
// It can be chosen only once a GIF is saved for the profile.
export function GifFace({ profileId, checked, onChange }) {
  const t = useT();
  const { data } = useWideGif(profileId);
  const saved = data && !data.error ? data : null;
  return (
    <label className={`clock-choice gif-face${saved ? "" : " is-empty"}`}>
      {saved
        ? <img src={saved.preview} width="458" height="196" alt="" />
        : <span className="gif-placeholder" aria-hidden="true">GIF</span>}
      <span>
        <input type="radio" name="clock-style" value={GIF} checked={checked} disabled={!saved}
               onChange={() => onChange(GIF)} />
        {t("clock.gif")}
      </span>
    </label>
  );
}

// Upload and its notes, under the faces. A file is saved for the profile as soon as it
// passes; choosing GIF is part of the draft like any other face.
export function GifUpload({ profileId, chosen, deviceState, onChoose }) {
  const t = useT();
  const qc = useQueryClient();
  const { data } = useWideGif(profileId);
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
  const problem = chosen && deviceState?.profile === profileId && ["missing", "broken"].includes(deviceState.state)
    ? t(`gif.device.${deviceState.state}`) : null;
  return (
    <div className="gif-upload">
      <div className="gif-upload-row">
        <label className={`btn btn-sm file-btn${busy ? " is-busy" : ""}`}>
          <Icon name="image" />{busy ? t("gif.uploading") : t(saved ? "gif.replace" : "gif.upload")}
          <input type="file" className="visually-hidden" accept="image/gif" disabled={busy} onChange={pick} />
        </label>
        {saved && <span className="gif-facts">{t("gif.facts", { frames: saved.frames, seconds: (saved.loop_ms / 1000).toFixed(1) })}</span>}
      </div>
      {saved?.speed === "slow" && <p className="gif-slow" role="status"><Icon name="alert" />{t("gif.slow", { fps: saved.fps })}</p>}
      {data?.error && <p className="error-text" role="alert">{t("gif.savedBroken")}</p>}
      {error && <p className="error-text" role="alert">{gifError(t, error)}</p>}
      {problem && <p className="error-text" role="alert">{problem}</p>}
      <p>{t("gif.recommended")} {t("gif.limits")}</p>
      <p className="muted">{t("gif.keptNow")}</p>
    </div>
  );
}
