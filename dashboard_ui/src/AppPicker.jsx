import React from "react";
import { useQuery } from "@tanstack/react-query";
import { useT } from "./i18n.jsx";
import { Icon } from "./ui.jsx";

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

const appName = path => path.split("/").pop().replace(/\.app$/, "");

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

export default function AppPicker({ app, onPick, pages, label }) {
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
  const [query, setQuery] = React.useState("");
  const [active, setActive] = React.useState(0);
  const anchor = React.useRef(null);
  const listId = React.useId();
  const close = (refocus = false) => {
    setOpen(false);
    setQuery("");
    setActive(0);
    if (refocus) anchor.current?.querySelector("button")?.focus();
  };
  // Click outside closes the list.
  React.useEffect(() => {
    if (!open) return;
    const away = e => { if (!anchor.current?.contains(e.target)) close(); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);
  const words = query.trim().toLowerCase();
  const apps = (catalog.data || []).filter(path => !words || appName(path).toLowerCase().includes(words));
  // The button is disabled while loading, so return focus to it once the pick settles.
  const pick = path => {
    close();
    choose(() => request("/pick", { path }))
      .then(() => setTimeout(() => anchor.current?.querySelector("button")?.focus()));
  };
  // Keep the highlighted row visible while moving with the arrow keys.
  React.useEffect(() => {
    if (open) document.getElementById(`${listId}-${active}`)?.scrollIntoView({ block: "nearest" });
  }, [open, active, listId]);
  const onKeyDown = e => {
    if (e.key === "Escape") { e.preventDefault(); close(true); }
    else if (e.key === "ArrowDown") { e.preventDefault(); setActive(i => Math.min(i + 1, apps.length - 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive(i => Math.max(i - 1, 0)); }
    else if (e.key === "Enter") { e.preventDefault(); if (apps[active]) pick(apps[active]); }
  };
  return <span className="app-picker">
    <span className="app-picker-anchor" ref={anchor}>
      <button type="button" className={"btn btn-sm" + (open ? " is-open" : "")} disabled={busy}
              aria-haspopup="listbox" aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}>
        <Icon name="layers" />{busy ? "…" : label || t(app ? "apps.repick" : "apps.pick")}
      </button>
      {open && <span className="app-menu">
        <span className="app-menu-search">
          <Icon name="search" />
          <input autoFocus type="text" role="combobox" aria-expanded="true" aria-controls={listId}
                 aria-activedescendant={apps.length ? `${listId}-${active}` : undefined}
                 aria-label={t("apps.search")} placeholder={t("apps.search")} value={query}
                 onChange={e => { setQuery(e.target.value); setActive(0); }} onKeyDown={onKeyDown} />
        </span>
        <ul id={listId} role="listbox" aria-label={t("apps.pick")} className="app-menu-list">
          {catalog.isFetching && !catalog.data && <li className="app-menu-empty">{t("loading")}…</li>}
          {catalog.data && !apps.length && <li className="app-menu-empty">{t("apps.none")}</li>}
          {apps.map((path, i) => {
            const name = appName(path);
            const twin = apps.filter(other => appName(other) === name).length > 1;
            return <li key={path} id={`${listId}-${i}`} role="option" aria-selected={i === active} title={path}
                       className={"app-menu-item" + (i === active ? " is-active" : "")}
                       onMouseEnter={() => setActive(i)} onMouseDown={e => e.preventDefault()} onClick={() => pick(path)}>
              <span className="app-menu-name">{name}</span>
              {twin && <span className="app-menu-path">{path}</span>}
            </li>;
          })}
        </ul>
      </span>}
    </span>
    {app?.fallback && <label className="btn btn-sm file-btn">
      <Icon name="image" />{t("apps.fallback")}
      <input type="file" className="visually-hidden" accept="image/png,image/jpeg,image/webp" disabled={busy} onChange={e => {
        const file = e.target.files[0];
        if (file) choose(async () => ({ ...app, icon: await fallbackIcon(file) }));
      }} />
    </label>}
    {(error || catalog.isError) && <span role="alert" className="error-text">{error || t("apps.failed")}</span>}
  </span>;
}
