import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Link,
  Outlet,
  RouterProvider,
  createHashHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from "@tanstack/react-router";
import Profiles from "./Profiles.jsx";
import { LiveProvider, useLive } from "./live.jsx";
import { Icon, ModelHint, Skeleton, ToastProvider, useToast, PageHead, getJson } from "./ui.jsx";
import { LangProvider, LangSwitch, useT } from "./i18n.jsx";
import "./styles.css";

const queryClient = new QueryClient();

function useStatus() {
  return useQuery({
    queryKey: ["status"],
    queryFn: () => getJson("api/status"),
    refetchInterval: 2000,
  });
}

function Layout() {
  const { live } = useLive();
  const t = useT();
  const nav = [
    { to: "/", label: t("nav.status"), icon: "activity", exact: true },
    { to: "/profiles", label: t("nav.profiles"), icon: "keyboard" },
    { to: "/settings", label: t("nav.settings"), icon: "sliders" },
  ];
  const on = !!live?.connected;
  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true"><span /><span /><span /><span /><span /><span /></span>
          <span className="brand-text">
            <span className="brand-name">OpenDeck</span>
            <span className="brand-tag">{t("brand.tagline")}</span>
          </span>
        </div>
        <nav className="nav">
          {nav.map((n) => (
            <Link key={n.to} to={n.to} activeOptions={{ exact: !!n.exact }} activeProps={{ className: "is-active" }}>
              <Icon name={n.icon} />
              {n.label}
            </Link>
          ))}
        </nav>
        <div className="sidebar-foot">
          <div className={`device-card${on ? " is-on" : ""}`}>
            <span className={`lamp${on ? " is-on" : ""}`} aria-hidden="true" />
            <span className="device-text">
              <span className="device-model">{live ? live.model : "—"}</span>
              <span className="device-state">
                {live ? t(on ? "status.connected" : "status.disconnected") : t("device.none")}
              </span>
            </span>
          </div>
          <LangSwitch />
        </div>
      </aside>
      <main className="content">
        <div className="content-inner">
          <Outlet />
        </div>
      </main>
    </div>
  );
}

function ScreenPreview({ screen }) {
  const t = useT();
  const keys = screen?.keys || [];
  if (!keys.some((k) => k.icon)) return <p className="preview-empty">{t("status.noScreen")}</p>;
  return (
    <div className="preview-keys">
      {Array.from({ length: 14 }, (_, i) => {
        const k = keys.find((x) => x.slot === `btn:${i}`);
        return (
          <span key={i} className={`preview-key${i === 13 ? " is-wide" : ""}`}>
            {k?.icon && <img src={`api/deck/screen/icon/${i}.png?rev=${k.rev}`} alt="" draggable={false}
                             onError={(e) => { e.currentTarget.style.visibility = "hidden"; }} />}
          </span>
        );
      })}
    </div>
  );
}

function Home() {
  const { data, isError } = useStatus();
  const { live } = useLive();
  const t = useT();
  const { data: deck } = useQuery({ queryKey: ["deck"], queryFn: () => getJson("api/deck") });
  const { data: screen } = useQuery({
    queryKey: ["deck-screen"],
    queryFn: () => getJson("api/deck/screen"),
    refetchInterval: 3000,
  });
  const head = <PageHead title={t("status.title")} subtitle={t("status.subtitle")} />;
  if (isError && !data) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!data) return <>{head}<Skeleton /></>;
  const dash = <span className="muted">—</span>;
  const on = !!live?.connected;
  const activeName = live && deck ? deck.profiles.items.find((p) => p.id === live.active_profile)?.name ?? live.active_profile : null;
  return (
    <>
      {head}
      <section className="overview" aria-label={t("status.figures")}>
        <div className={`card hero${on ? " is-on" : ""}`}>
          <div className="hero-top">
            <span className="hero-icon"><Icon name="cpu" /></span>
            <span className={`pill${on ? " is-on" : ""}`}>
              <span className={`lamp${on ? " is-on" : ""}`} aria-hidden="true" />
              {live ? t(on ? "status.connected" : "status.disconnected") : t("status.waiting")}
            </span>
          </div>
          <span className="hero-label">{t("status.model")}</span>
          <span className="hero-value">{live ? live.model : "—"}</span>
          {live && <ModelHint model={live.model} source={live.model_source} />}
          <span className="hero-foot">
            {t(data.ok ? "status.serverRunning" : "status.serverError")} · <span className="mono">127.0.0.1</span>
          </span>
        </div>
        <div className="card stat">
          <span className="stat-icon"><Icon name="layers" /></span>
          <span className="stat-label">{t("status.activeProfile")}</span>
          <span className="stat-value">{activeName ?? dash}</span>
          {deck && <span className="stat-note">{t("status.profilesCount", { n: deck.profiles.items.length, max: deck.profiles.max_active })}</span>}
        </div>
        <div className="card stat">
          <span className="stat-icon"><Icon name="hash" /></span>
          <span className="stat-label">{t("status.page")}</span>
          <span className="stat-value">{live ? (screen?.page_name || live.page) : dash}</span>
          {live && screen?.page_name && <span className="stat-note mono">#{live.page}</span>}
        </div>
      </section>

      <section className="card preview" aria-labelledby="preview-title">
        <div className="card-head">
          <div>
            <h2 id="preview-title" className="card-title">{t("status.livePreview")}</h2>
            <p className="card-sub">{t("status.livePreviewNote")}</p>
          </div>
          <Link to="/profiles" className="btn btn-quiet">{t("status.editKeys")}<Icon name="arrowRight" /></Link>
        </div>
        <div className="preview-body"><ScreenPreview screen={screen} /></div>
      </section>

      <section className="shortcuts" aria-label={t("status.quick")}>
        <Link to="/profiles" className="card shortcut">
          <span className="shortcut-icon"><Icon name="keyboard" /></span>
          <span className="shortcut-text"><b>{t("nav.profiles")}</b><span>{t("status.quickProfiles")}</span></span>
          <Icon name="arrowRight" className="shortcut-arrow" />
        </Link>
        <Link to="/settings" className="card shortcut">
          <span className="shortcut-icon"><Icon name="sliders" /></span>
          <span className="shortcut-text"><b>{t("nav.settings")}</b><span>{t("status.quickSettings")}</span></span>
          <Icon name="arrowRight" className="shortcut-arrow" />
        </Link>
      </section>
    </>
  );
}

const emptyRow = (fields) => Object.fromEntries(fields.map((f) => [f.path, f.type === "bool" ? false : f.type === "nullable_string" ? null : ""]));

function Field({ spec, value, onChange }) {
  const tr = useT();
  const t = spec.type;
  if (t === "bool")
    return (
      <span className="switch-wrap">
        <input className="switch" type="checkbox" role="switch" checked={!!value} onChange={(e) => onChange(e.target.checked)} />
        <span className="switch-text">{tr(value ? "settings.on" : "settings.off")}</span>
      </span>
    );
  if (t === "int" || t === "number")
    return (
      <input
        className="control"
        type="number"
        step={t === "int" ? 1 : "any"}
        value={value ?? ""}
        onChange={(e) => onChange(e.target.value === "" ? "" : Number(e.target.value))}
      />
    );
  if (t === "enum" || t === "enum_int" || t === "enum_null")
    return (
      <select
        className="control"
        value={value ?? ""}
        onChange={(e) => {
          const v = e.target.value;
          onChange(v === "" ? null : t === "enum_int" ? Number(v) : v);
        }}
      >
        {t === "enum_null" && <option value="">{tr("settings.autoDetect")}</option>}
        {spec.options.map((o) => (
          <option key={o} value={o}>{tr.option(spec.path, o)}</option>
        ))}
      </select>
    );
  if (t === "string" || t === "nullable_string")
    return (
      <input
        className="control"
        type="text"
        value={value ?? ""}
        onChange={(e) => onChange(t === "nullable_string" && e.target.value === "" ? null : e.target.value)}
      />
    );
  if (t === "slot_list") {
    const cells = Array.from({ length: 10 }, (_, i) => (value || [])[i] ?? "");
    return (
      <div className="slot-list">
        <div className="slot-grid">
          {cells.map((x, i) => (
            <span key={i} className={`slot-cell${x ? "" : " is-empty"}`}>{x ? tr(`home.${x}`) : i + 1}</span>
          ))}
        </div>
        <span className="row-help">{tr("settings.homeLayoutHelp")}</span>
        <button type="button" className="btn btn-sm btn-quiet" onClick={() => onChange([...spec.default])}>
          <Icon name="rotateCcw" />{tr("settings.resetDefault")}
        </button>
      </div>
    );
  }
  if (t === "string_list" || t === "host_list")
    return (
      <textarea
        className="control"
        rows={3}
        placeholder={tr("settings.onePerLine")}
        value={(value || []).map((x) => x ?? "").join("\n")}
        onChange={(e) =>
          onChange(e.target.value === "" ? [] : e.target.value.split("\n").map((x) => (t === "host_list" && x === "" ? null : x)))
        }
      />
    );
  if (t === "object_list")
    return (
      <div className="obj-list">
        {(value || []).map((row, i) => (
          <div key={i} className="obj-row">
            {spec.fields.map((f) => (
              <label key={f.path} className="obj-field">
                {tr.field(spec.path, f.path)}
                <Field spec={f} value={row[f.path]} onChange={(v) => onChange(value.map((r, j) => (j === i ? { ...r, [f.path]: v } : r)))} />
              </label>
            ))}
            <button type="button" className="btn btn-quiet btn-danger" onClick={() => onChange(value.filter((_, j) => j !== i))}><Icon name="trash" />{tr("settings.remove")}</button>
          </div>
        ))}
        <button type="button" className="btn" onClick={() => onChange([...(value || []), emptyRow(spec.fields)])}><Icon name="plus" />{tr("settings.add")}</button>
      </div>
    );
  return <code className="mono">{JSON.stringify(value)}</code>;
}

function Settings() {
  const qc = useQueryClient();
  const toast = useToast();
  const { data, isError } = useQuery({
    queryKey: ["settings"],
    queryFn: () => getJson("api/settings"),
    refetchInterval: 1500, // 설정 파일·장치 쪽 변경을 화면에 반영
  });
  const [draft, setDraft] = React.useState({}); // 저장 전 편집: Save 를 누르기 전에는 적용되지 않는다
  const [errors, setErrors] = React.useState({});
  const [saving, setSaving] = React.useState(false);
  const [query, setQuery] = React.useState("");
  const t = useT();
  const head = <PageHead title={t("settings.title")} subtitle={t("settings.subtitle")} />;
  if (isError && !data) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!data) return <>{head}<Skeleton /></>;
  const view = (path) => (path in draft ? draft[path] : data.values[path]);
  const changes = Object.keys(draft).length;
  const dirty = changes > 0;
  const save = async () => {
    setSaving(true);
    try {
      const r = await fetch("api/settings", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ values: draft }),
      });
      const body = await r.json();
      if (r.ok) {
        setDraft({});
        setErrors({});
        qc.setQueryData(["settings"], body);
        toast(t("settings.savedToast"));
      } else {
        setErrors(body.errors || { _: body.error });
        toast(t.error(body.error) || t("serverUnreachable"), "error");
      }
    } catch {
      toast(t("serverUnreachable"), "error");
    }
    setSaving(false);
  };
  const q = query.trim().toLowerCase();
  const match = (s) => !q || s.path.toLowerCase().includes(q) || t.setting(s.path).toLowerCase().includes(q) || t.group(s.group).toLowerCase().includes(q);
  const shown = data.schema.filter(match);
  const groups = [...new Set(data.schema.map((s) => s.group))];
  const shownGroups = groups.filter((g) => shown.some((s) => s.group === g));
  const jump = (g) => document.getElementById(`group-${g}`)?.scrollIntoView({ behavior: "smooth", block: "start" });
  return (
    <>
      {head}
      <div className="settings-layout">
        <nav className="settings-nav" aria-label={t("settings.sections")}>
          <label className="search">
            <Icon name="search" />
            <input type="search" placeholder={t("settings.search")} aria-label={t("settings.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
          <ul>
            {shownGroups.map((g) => {
              const n = Object.keys(draft).filter((p) => data.schema.find((s) => s.path === p)?.group === g).length;
              return (
                <li key={g}>
                  <button type="button" onClick={() => jump(g)}>
                    <span>{t.group(g)}</span>
                    {n > 0 && <span className="dot-count">{n}</span>}
                  </button>
                </li>
              );
            })}
          </ul>
        </nav>
        <div className="settings">
          {shownGroups.length === 0 && <p className="empty-state"><Icon name="search" />{t("settings.noMatch", { q: query })}</p>}
          {shownGroups.map((g) => (
            <section key={g} className="card group" aria-labelledby={`group-${g}`}>
              <h2 id={`group-${g}`} className="card-title">{t.group(g)}</h2>
              {shown.filter((s) => s.group === g).map((s) => {
                const Row = s.type === "object_list" || s.type === "slot_list" ? "div" : "label"; // 목록 편집기는 안에 자체 라벨이 있다
                const changed = s.path in draft;
                return (
                  <Row key={s.path} className={`row${changed ? " is-changed" : ""}${s.type === "object_list" || s.type === "slot_list" ? " is-stacked" : ""}`}>
                    <span className="row-label">
                      <span className="row-name">{t.setting(s.path)}</span>
                      <span className="row-path">{s.path}</span>
                    </span>
                    <span className="row-control">
                      <Field spec={s} value={view(s.path)} onChange={(v) => setDraft((d) => ({ ...d, [s.path]: v }))} />
                      {errors[s.path] && <span className="error-text"><Icon name="alert" />{t.error(errors[s.path])}</span>}
                    </span>
                  </Row>
                );
              })}
            </section>
          ))}
        </div>
      </div>
      <div className={`action-bar${dirty ? " is-dirty" : ""}`}>
        <span className="action-status">
          {dirty ? <><span className="dirty-dot" aria-hidden="true" />{t("settings.changes", { n: changes })}</> : <span className="muted">{t("settings.subtitle")}</span>}
          {errors._ && <span className="error-text">{t.error(errors._)}</span>}
        </span>
        <span className="action-buttons">
          <button type="button" className="btn" disabled={!dirty || saving} onClick={() => { setDraft({}); setErrors({}); }}>{t("settings.discard")}</button>
          <button type="button" className="btn btn-primary" disabled={!dirty || saving} onClick={save}><Icon name="check" />{t("settings.save")}</button>
        </span>
      </div>
    </>
  );
}

// 화면 코드에서 예외가 나도 빈 "Something went wrong!" 대신 다시 시도할 수 있게 한다
function RouteError({ error, reset }) {
  const t = useT();
  return (
    <div className="notice route-error">
      <Icon name="alert" />
      <span>{t("serverUnreachable")} <span className="mono muted">{String(error?.message || error)}</span></span>
      <button type="button" className="btn btn-sm" onClick={() => { reset?.(); queryClient.invalidateQueries(); }}>{t("retry")}</button>
    </div>
  );
}

const rootRoute = createRootRoute({ component: Layout, errorComponent: RouteError });
const indexRoute = createRoute({ getParentRoute: () => rootRoute, path: "/", component: Home });
const settingsRoute = createRoute({ getParentRoute: () => rootRoute, path: "/settings", component: Settings });
const profilesRoute = createRoute({ getParentRoute: () => rootRoute, path: "/profiles", component: Profiles });
const router = createRouter({
  routeTree: rootRoute.addChildren([indexRoute, profilesRoute, settingsRoute]),
  history: createHashHistory(),
});

ReactDOM.createRoot(document.getElementById("root")).render(
  <QueryClientProvider client={queryClient}>
    <LangProvider>
      <ToastProvider>
        <LiveProvider>
          <RouterProvider router={router} />
        </LiveProvider>
      </ToastProvider>
    </LangProvider>
  </QueryClientProvider>,
);
