import React from "react";
import { useQuery } from "@tanstack/react-query";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { requestJson } from "../../../shared/api/client.js";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { useListPlacement } from "../../../shared/ui/useListPlacement.js";

const request = (endpoint, body) =>
  requestJson("api/apps" + endpoint, body === undefined ? {} : { method: "POST", body });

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

// The picker's two lists, in tab order. The server leaves helpers and background apps out.
export const APP_GROUPS = ["mine", "system"];

// What the list shows: without a search, the open tab's apps; with one, matches from both
// lists, each under its own heading. Each section is { group, apps: [path] }, sorted by name.
export function appSections(entries, tab, query) {
  const words = query.trim().toLowerCase();
  const sorted = [...entries].sort((a, b) => appName(a.path).localeCompare(appName(b.path)));
  const of = (group) => sorted.filter((a) => a.group === group && (!words || appName(a.path).toLowerCase().includes(words))).map((a) => a.path);
  if (!words) return [{ group: tab, apps: of(tab) }];
  return APP_GROUPS.map((group) => ({ group, apps: of(group) })).filter((s) => s.apps.length);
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

export default function AppPicker({ app, onPick, pages, label, onInteraction }) {
  const t = useT();
  const [open, setOpen] = React.useState(false);
  const [busy, setBusy] = React.useState(false);
  // Keep the target while the menu or the async application lookup is active.
  const activePicker = open || busy;
  React.useEffect(() => {
    if (!activePicker || !onInteraction) return;
    onInteraction(true);
    return () => onInteraction(false);
  }, [activePicker]); // Pair open and close with the same target, even across live updates.
  const [error, setError] = React.useState("");
  const catalog = useQuery({
    queryKey: ["installedApps"], queryFn: () => request(""), enabled: open,
  });
  const [tab, setTab] = React.useState("mine");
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
      setError(t(e.status === 404 ? "apps.missing" : "apps.failed"));
    } finally {
      setBusy(false);
    }
  }
  const [query, setQuery] = React.useState("");
  const [active, setActive] = React.useState(0);
  const anchor = React.useRef(null);
  const button = React.useRef(null);
  const menu = React.useRef(null);
  const listId = React.useId();
  const close = (refocus = false) => {
    setOpen(false);
    setQuery("");
    setActive(0);
    setTab("mine");
    if (refocus) anchor.current?.querySelector("button")?.focus();
  };
  useListPlacement(open, button, menu, { width: 300, minHeight: 130 }, () => close());
  // Click outside closes the list.
  React.useEffect(() => {
    if (!open) return;
    const away = e => { if (!anchor.current?.contains(e.target)) close(); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);
  const entries = catalog.data || [];
  const sections = appSections(entries, tab, query);
  const apps = sections.flatMap((s) => s.apps);
  const searching = query.trim() !== "";
  const count = (group) => entries.filter((a) => a.group === group).length;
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
      <button ref={button} type="button" className={"btn btn-sm" + (open ? " is-open" : "")} disabled={busy}
              aria-haspopup="listbox" aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}>
        <Icon name="layers" />{busy ? "…" : label || t(app ? "apps.repick" : "apps.pick")}
      </button>
      {/* In the top layer, 4px under the button like every list; the search box and tabs plus
          one row must fit below before it opens above. */}
      {open && <span ref={menu} className="app-menu" popover="manual">
        <span className="app-menu-search">
          <Icon name="search" />
          <input autoFocus type="text" role="combobox" aria-expanded="true" aria-controls={listId}
                 aria-activedescendant={apps.length ? `${listId}-${active}` : undefined}
                 aria-label={t("apps.search")} placeholder={t("apps.search")} value={query}
                 onChange={e => { setQuery(e.target.value); setActive(0); }} onKeyDown={onKeyDown} />
        </span>
        <span className="app-menu-tabs" role="tablist" aria-label={t("apps.pick")}>
          {APP_GROUPS.map((group) => (
            <button key={group} type="button" role="tab" aria-selected={!searching && tab === group}
                    className={"app-menu-tab" + (!searching && tab === group ? " is-selected" : "")}
                    onMouseDown={e => e.preventDefault()}
                    onClick={() => { setTab(group); setQuery(""); setActive(0); }}>
              {t(`apps.group.${group}`)}{catalog.data && <span className="app-menu-count">{count(group)}</span>}
            </button>
          ))}
        </span>
        <ul id={listId} role="listbox" aria-label={t("apps.pick")} className="app-menu-list">
          {catalog.isFetching && !catalog.data && <li className="app-menu-empty">{t("loading")}…</li>}
          {catalog.data && !apps.length && <li className="app-menu-empty">{t("apps.none")}</li>}
          {sections.map((section) => [
            searching && <li key={`h-${section.group}`} role="presentation" className="app-menu-heading">
              {t(`apps.group.${section.group}`)}
            </li>,
            ...section.apps.map((path) => {
            const i = apps.indexOf(path);
            const name = appName(path);
            const twin = apps.filter(other => appName(other) === name).length > 1;
            return <li key={path} id={`${listId}-${i}`} role="option" aria-selected={i === active} title={path}
                       className={"app-menu-item" + (i === active ? " is-active" : "")}
                       onMouseEnter={() => setActive(i)} onMouseDown={e => e.preventDefault()} onClick={() => pick(path)}>
              <span className="app-menu-name">{name}</span>
              {twin && <span className="app-menu-path">{path}</span>}
            </li>;
            }),
          ])}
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
