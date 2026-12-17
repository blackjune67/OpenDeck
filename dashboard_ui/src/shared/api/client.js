// The dashboard's one JSON transport. Two failure styles are kept apart on purpose:
// - readJson / requestJson throw on a non-2xx answer, so react-query retries and keeps
//   the last good data instead of caching an error body as data.
// - sendJson resolves with { ok, status, body } so a form can show the server's
//   error / message / errors next to the fields.

const JSON_HEADERS = { "Content-Type": "application/json" };

export class HttpError extends Error {
  constructor(url, status) {
    super(`${url}: HTTP ${status}`);
    this.status = status;
  }
}

const init = (method, body) =>
  body === undefined ? { method } : { method, headers: JSON_HEADERS, body: JSON.stringify(body) };

// GET or POST, throwing HttpError when the answer is not 2xx.
export async function requestJson(url, { method = "GET", body } = {}) {
  const r = await fetch(url, init(method, body));
  if (!r.ok) throw new HttpError(url, r.status);
  return r.json();
}

export const readJson = (url) => requestJson(url);

// Always resolves with the parsed answer. A body that is not JSON rejects, unless
// fallbackBody is given, in which case that value stands in for it.
export async function sendJson(method, url, body, { fallbackBody } = {}) {
  // Same request shape as before the refactor: the JSON header is always sent.
  const r = await fetch(url, { method, headers: JSON_HEADERS, body: body === undefined ? undefined : JSON.stringify(body) });
  const parsed = fallbackBody === undefined ? await r.json() : await r.json().catch(() => fallbackBody);
  return { ok: r.ok, status: r.status, body: parsed };
}
