import { useQuery } from "@tanstack/react-query";
import { HttpError } from "../api/client.js";

// A profile's wide-key GIF, kept on the computer by profile id. The server checks and converts
// it; the answer carries the facts and the first frame as the deck shows it (`preview`).
export const wideGifKey = (id) => ["wide-gif", id];
const url = (id) => `api/media/wide-gif/${encodeURIComponent(id)}`;

// The saved GIF, `null` when the profile has none, or `{ error }` when the saved file no longer
// passes (422). Any other failure throws, so react-query tries again instead of calling it broken.
// Raw bytes go up and JSON comes back, so this does not use the JSON transport in api/client.js.
export async function readWideGif(id) {
  const r = await fetch(url(id));
  if (r.status === 404) return null;
  if (r.status === 422) {
    const body = await r.json().catch(() => ({}));
    return { ...body, error: body?.error || "broken_gif" };
  }
  if (!r.ok) throw new HttpError(url(id), r.status);
  return r.json();
}

export const useWideGif = (id, enabled = true) =>
  useQuery({ queryKey: wideGifKey(id), queryFn: () => readWideGif(id), enabled: enabled && !!id });

// Sends the raw file. Resolves `{ ok, status, body }`; a refused file is not saved.
export async function uploadWideGif(id, file) {
  const r = await fetch(url(id), { method: "POST", headers: { "Content-Type": "image/gif" }, body: file });
  const body = await r.json().catch(() => ({}));
  return { ok: r.ok, status: r.status, body: r.ok ? body : { ...body, error: body?.error || "other" } };
}
