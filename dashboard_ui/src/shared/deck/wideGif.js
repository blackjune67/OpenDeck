import { useQuery } from "@tanstack/react-query";

// A profile's wide-key GIF, kept on the computer by profile id. The server checks and converts
// it; the answer carries the facts and the first frame as the deck shows it (`preview`).
export const wideGifKey = (id) => ["wide-gif", id];
const url = (id) => `api/media/wide-gif/${encodeURIComponent(id)}`;

// The saved GIF, `null` when the profile has none, or `{ error }` when the saved file no longer passes.
export async function readWideGif(id) {
  const r = await fetch(url(id));
  if (r.status === 404) return null;
  const body = await r.json().catch(() => ({}));
  if (!r.ok) return { ...body, error: body?.error || "other" };
  return body;
}

export const useWideGif = (id, enabled = true) =>
  useQuery({ queryKey: wideGifKey(id), queryFn: () => readWideGif(id), enabled: enabled && !!id });

// Sends the raw file. Resolves `{ ok, status, body }`; a refused file is not saved.
export async function uploadWideGif(id, file) {
  const r = await fetch(url(id), { method: "POST", headers: { "Content-Type": "image/gif" }, body: file });
  const body = await r.json().catch(() => ({}));
  return { ok: r.ok, status: r.status, body: r.ok ? body : { ...body, error: body?.error || "other" } };
}
