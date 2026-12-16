import React from "react";
import { useQuery } from "@tanstack/react-query";
import { useT } from "./i18n.jsx";

async function request(endpoint, body) {
  const response = await fetch("api/apps" + endpoint, body && {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error(String(response.status));
  return response.json();
}

export function useMissingApps(keys) {
  const paths = keys.filter(item => item?.type === "app").map(item => item.path);
  return useQuery({
    queryKey: ["missingApps", paths],
    queryFn: () => request("/missing", { paths }),
    enabled: paths.length > 0,
    refetchInterval: 3000,
  }).data || [];
}

export async function fallbackIcon(file) {
  const bitmap = await createImageBitmap(file);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 196;
  const scale = 196 / Math.max(bitmap.width, bitmap.height);
  const w = bitmap.width * scale, h = bitmap.height * scale;
  canvas.getContext("2d").drawImage(bitmap, (196 - w) / 2, (196 - h) / 2, w, h);
  bitmap.close();
  return canvas.toDataURL("image/png").split(",")[1];
}

export default function AppPicker({ app, onPick, pages }) {
  const t = useT();
  const [open, setOpen] = React.useState(false);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  const catalog = useQuery({
    queryKey: ["installedApps"], queryFn: () => request(""), enabled: open,
    select: paths => [...paths].sort((a, b) => a.split("/").pop().localeCompare(b.split("/").pop())),
  });
  // Ignore a late response after changing the selected slot or discarding a draft.
  const latest = React.useRef();
  React.useEffect(() => {
    latest.current = { pages, onPick };
    return () => { latest.current = null; };
  });
  async function choose(load) {
    setBusy(true);
    setError("");
    try {
      const key = await load();
      if (latest.current?.pages === pages) latest.current.onPick(key);
      setOpen(false);
    } catch (e) {
      setError(t(e.message === "404" ? "apps.missing" : "apps.failed"));
    } finally {
      setBusy(false);
    }
  }
  return <>
    <button type="button" className="btn" disabled={busy} onClick={() => setOpen(!open)}>
      {busy ? "…" : t(app ? "apps.repick" : "apps.pick")}
    </button>
    {open && <select style={{ maxWidth: "100%" }} aria-label={t("apps.pick")} disabled={busy || catalog.isFetching} value=""
      onChange={e => { const path = e.target.value; choose(() => request("/pick", { path })); }}>
      <option value="" disabled>{catalog.isFetching ? "…" : t("apps.pick")}</option>
      {catalog.data?.map(path => <option key={path} value={path}>{path.split("/").pop()} · {path}</option>)}
    </select>}
    {app?.fallback && <label>{t("apps.fallback")}
      <input type="file" accept="image/png,image/jpeg,image/webp" disabled={busy} onChange={e => {
        const file = e.target.files[0];
        if (file) choose(async () => ({ ...app, icon: await fallbackIcon(file) }));
      }} />
    </label>}
    {(error || catalog.isError) && <span role="alert">{error || t("apps.failed")}</span>}
  </>;
}
