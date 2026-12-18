import ControlPermission from "./ControlPermission.jsx";
import MarketSettings from "./market/MarketSettings.jsx";
import Updates from "./Updates.jsx";
import { useNativeDraft } from "../../shared/nativeUpdates.js";
import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useBlocker } from "@tanstack/react-router";
import {
  META, blockedBy, buildTabs, changedPaths, dashboardChange, draftProblems, matches, placeOf, same, withValue,
} from "../../domain/settingsForm.js";
import { readJson, requestJson, sendJson } from "../../shared/api/client.js";
import { makeT, useT } from "../../shared/i18n/i18n.jsx";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { PageHead } from "../../shared/ui/PageHead.jsx";
import { Skeleton } from "../../shared/ui/Skeleton.jsx";
import { useToast } from "../../shared/ui/Toast.jsx";
import { SettingRow, controlId } from "./SettingRow.jsx";
import IntegrationCards from "./IntegrationCards.jsx";
import { useDeck } from "../../shared/deck/queries.js";
import { TAB_EVENT, TAB_KEY } from "../../shared/settingsTab.js";

// The top-bar selector applies device_model immediately on every page.
const isDraftSetting = (spec) => spec.path !== "device_model" && !META[spec.path]?.connection;
const readTab = () => { try { return localStorage.getItem(TAB_KEY); } catch { return null; } };
const writeTab = (id) => { try { localStorage.setItem(TAB_KEY, id); } catch { /* 이번 화면에서만 기억 */ } };
// Focus an element, or the first control inside it when it is a wrapper (choice rows, lists).
const focusById = (id) => {
  if (typeof document === "undefined") return;
  const el = document.getElementById(id);
  const target = el?.matches("input, select, textarea, button") ? el
    : el?.querySelector('[tabindex="0"]') || el?.querySelector("input:not([disabled]), select, textarea, button:not([disabled])");
  target?.focus();
};
// The dashboard's address on another port, keeping this page's protocol and host.
const urlFor = (port) => (typeof location !== "undefined" ? `${location.protocol}//${location.hostname}:${port}/` : `:${port}/`);
// In the narrow layout the tabs scroll sideways; keep the selected one in view.
const centerTab = (id) => {
  if (typeof document === "undefined") return;
  const el = document.getElementById(`settings-tab-${id}`);
  const list = el?.parentElement;
  if (list && list.scrollWidth > list.clientWidth) list.scrollLeft = el.offsetLeft - (list.clientWidth - el.clientWidth) / 2;
};

// The route: the settings screen plus a guard against leaving with unsaved changes.
export default function SettingsPage() {
  const t = useT();
  const [unsaved, setUnsaved] = React.useState(0);
  const blocker = useBlocker({ shouldBlockFn: () => unsaved > 0, enableBeforeUnload: () => unsaved > 0, withResolver: true });
  return (
    <>
      <SettingsView onUnsaved={setUnsaved} />
      {blocker.status === "blocked" && (
        <ConfirmDialog title={t("settings.leaveTitle")} danger buttons={[
          { label: t("settings.leave"), onClick: blocker.proceed },
          { label: t("settings.stay"), onClick: blocker.reset },
        ]}>
          <p>{t("settings.leaveBody", { n: unsaved })}</p>
        </ConfirmDialog>
      )}
    </>
  );
}

// The screen itself, without the router, so it can be rendered on its own.
export function SettingsView({ onUnsaved = () => {} }) {
  const qc = useQueryClient();
  const toast = useToast();
  const t = useT();
  const other = React.useMemo(() => makeT(t.lang === "ko" ? "en" : "ko"), [t.lang]);
  const { data, isError, refetch } = useQuery({
    queryKey: ["settings"],
    queryFn: () => readJson("api/settings"),
    refetchInterval: 1500, // 설정 파일·장치 쪽 변경을 화면에 반영
  });
  // base: the values this edit started from. draft: only the settings changed against it.
  const [base, setBase] = React.useState(null);
  const [draft, setDraft] = React.useState({});
  const [serverErrors, setServerErrors] = React.useState({});
  const [saving, setSaving] = React.useState(false);
  const [query, setQuery] = React.useState("");
  const [tab, setTab] = React.useState(readTab);
  React.useEffect(() => {
    const follow = (e) => { if (typeof e.detail === "string") setTab(e.detail); };
    globalThis.addEventListener?.(TAB_EVENT, follow);
    return () => globalThis.removeEventListener?.(TAB_EVENT, follow);
  }, []);
  const [advanced, setAdvanced] = React.useState({});
  const [seenServer, setSeenServer] = React.useState(null); // the outside change the user already saw
  const [dialog, setDialog] = React.useState(null);
  const [afterSave, setAfterSave] = React.useState(null);
  const [focusPath, setFocusPath] = React.useState(null);

  const dirty = Object.keys(draft).length > 0;
  useNativeDraft(dirty);
  const server = data?.values;
  // Follow the server while nothing is being edited; during an edit keep the start values.
  React.useEffect(() => {
    if (server && (!base || !dirty)) setBase(server);
  }, [server, dirty]); // eslint-disable-line react-hooks/exhaustive-deps
  React.useEffect(() => onUnsaved(Object.keys(draft).length), [draft, onUnsaved]);

  // D200X 전용(물리 버튼·노브) 설정은 덱에 그 입력이 있을 때만 보인다. 모델을 모르면 숨긴다. 숨겨도 저장값은 그대로다.
  const { data: deck } = useDeck();
  const extraInputs = deck?.model?.extra_inputs === true;
  const tabs = React.useMemo(() => (data ? buildTabs(data.schema, { extraInputs }) : []), [data?.schema, extraInputs]); // eslint-disable-line react-hooks/exhaustive-deps
  React.useEffect(() => centerTab(tab), [tab, !!(data && base)]); // eslint-disable-line react-hooks/exhaustive-deps
  React.useEffect(() => {
    if (!focusPath) return;
    const marketOff = focusPath.startsWith("market.") && (draft["market.enabled"] ?? base?.["market.enabled"]) !== true;
    focusById(controlId(marketOff ? "market.enabled" : focusPath));
    setFocusPath(null);
  }, [focusPath]);

  const head = <PageHead title={t("settings.title")} />;
  if (isError && !data)
    return (
      <>{head}
        <p className="notice"><Icon name="alert" />{t("serverUnreachable")}
          <button type="button" className="btn btn-sm" onClick={() => refetch()}>{t("retry")}</button></p>
      </>
    );
  if (!data || !base) return <>{head}<Skeleton /></>;

  const schema = data.schema;
  // Connections are confirmed separately from the settings draft.
  const paths = schema.filter(isDraftSetting).map((s) => s.path);
  const view = (path) => (path in draft ? draft[path] : base[path]);
  const values = { ...base, ...draft };
  const problems = draftProblems(schema, draft);
  const errors = { ...serverErrors, ...problems };
  const outside = changedPaths(base, server, paths);
  const conflict = dirty && outside.length > 0 && !same(seenServer, server);
  const current = tabs.find((x) => x.id === tab) ? tab : tabs.find((x) => x.id === "general") ? "general" : tabs[0].id;

  const pickTab = (id) => { setTab(id); writeTab(id); };
  const reveal = (path) => {
    const at = placeOf(tabs, path);
    if (!at) return;
    setQuery("");
    pickTab(at.tab);
    if (at.advanced) setAdvanced((a) => ({ ...a, [at.tab]: true }));
    setFocusPath(path);
  };
  const setValue = (path, value) => {
    setDraft((d) => withValue(d, base, path, value));
    setServerErrors((e) => { if (!(path in e)) return e; const { [path]: _, ...rest } = e; return rest; });
  };
  const discard = () => { setDraft({}); setServerErrors({}); setBase(server); setSeenServer(null); };

  const changeConnection = async (values) => {
    setSaving(true);
    try {
      const updated = await requestJson("api/settings", { method: "PUT", body: { values } });
      await qc.cancelQueries({ queryKey: ["settings"] });
      qc.setQueryData(["settings"], updated);
    } finally {
      setSaving(false);
    }
  };

  const doSave = async () => {
    setDialog(null);
    const values = { ...draft }; // 저장하는 동안 화면은 잠기고, 보낼 내용은 이 순간의 초안이다
    const change = dashboardChange(values, base);
    setSaving(true);
    try {
      const r = await sendJson("PUT", "api/settings", { values });
      if (r.ok) {
        setDraft({});
        setServerErrors({});
        setSeenServer(null);
        setBase(r.body.values);
        qc.setQueryData(["settings"], r.body);
        toast(t("settings.savedToast"));
        setAfterSave(change);
      } else {
        const errs = r.body.errors || { _: r.body.error };
        setServerErrors(errs);
        toast(t.error(r.body.error) || t("serverUnreachable"), "error");
        const first = paths.find((p) => p in errs);
        if (first) reveal(first);
      }
    } catch {
      toast(t("serverUnreachable"), "error");
    }
    setSaving(false);
  };
  const save = () => {
    const change = dashboardChange(draft, base);
    if (!change) return doSave();
    const url = urlFor(change.port);
    setDialog({
      title: t(change.kind === "off" ? "settings.offTitle" : "settings.portTitle"),
      body: change.kind === "off" ? t("settings.offBody") : t("settings.portBody", { url }),
      danger: change.kind === "off",
      buttons: [{ label: t("settings.saveAnyway"), onClick: doSave }, { label: t("dialog.cancel"), onClick: () => setDialog(null) }],
    });
  };

  // Changes and problems per tab, for the badges.
  const marked = new Set([...Object.keys(draft), ...Object.keys(errors).filter((p) => p !== "_")]);
  const countIn = (x) => [...x.items, ...x.advanced].filter((s) => marked.has(s.path)).length;
  const errorIn = (x) => [...x.items, ...x.advanced].some((s) => s.path in errors);

  const row = (spec, { jump, showPath } = {}) => (
    <SettingRow key={spec.path} spec={spec} value={view(spec.path)} changed={spec.path in draft}
                error={errors[spec.path]} blocker={blockedBy(spec.path, values)} disabled={saving}
                showPath={showPath} onChange={(v) => setValue(spec.path, v)}
                onJump={jump ? () => reveal(spec.path) : undefined}
                jumpLabel={jump ? t("settings.openInTab", { tab: t.tab(jump) }) : undefined} />
  );

  const q = query.trim();
  const found = (spec) => matches(q, spec.path, [
    t.setting(spec.path), t.help(spec.path), other.setting(spec.path), other.help(spec.path),
    ...(spec.path === "market.views" ? spec.options.flatMap((id) => [t("market.view." + id), other("market.view." + id)]) : []),
    ...(spec.indicators || []).map((item) => item.label),
  ]);
  const showPermission = !!q && matches(q, "macos", [
    t("permission.title"), other("permission.title"), t("permission.help"), other("permission.help"),
    "손쉬운 사용", "accessibility",
  ]);
  const showClaude = q ? matches(q, "claude statusline", [t("claude.title"), other("claude.title"), "클로드"]) : current === "integrations";
  // The Agy host is edited in its connection dialog. Both keys find the same row.
  const connections = (tabs.find((x) => x.id === "integrations")?.items || []).filter((s) => {
    if (isDraftSetting(s) || s.path === "agy.host") return false;
    if (!q) return current === "integrations";
    return found(s) || (s.path === "agy.enabled" && found({ path: "agy.host" }));
  });
  const integrations = <IntegrationCards claude={showClaude} specs={connections} values={server}
                                          saving={saving} onChange={changeConnection} />;
  const results = q ? tabs.map((x) => ({
    tab: x, specs: [...x.items, ...x.advanced].filter((s) => isDraftSetting(s) && found(s)),
  })).filter((r) => r.specs.length || (r.tab.id === "device" && showPermission)) : [];
  const resultCount = results.reduce((n, r) => n + r.specs.length, Number(showClaude) + Number(showPermission) + connections.length);
  const shown = tabs.find((x) => x.id === current);
  const items = shown.items.filter(isDraftSetting);
  const openAdv = !!advanced[current] || shown.advanced.some((s) => marked.has(s.path));
  const moveTab = (e, i) => {
    const keys = { ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 };
    if (!(e.key in keys)) return;
    e.preventDefault();
    const next = tabs[(keys[e.key] + tabs.length) % tabs.length].id;
    pickTab(next);
    focusById(`settings-tab-${next}`);
  };
  const problemCount = Object.keys(problems).length;
  const fieldErrors = paths.filter((p) => p in errors);

  return (
    <>
      <PageHead title={t("settings.title")}>
        <label className="search settings-search">
          <Icon name="search" />
          <input type="search" placeholder={t("settings.search")} aria-label={t("settings.search")} value={query}
                 onChange={(e) => setQuery(e.target.value)}
                 onKeyDown={(e) => e.key === "Escape" && setQuery("")} />
        </label>
      </PageHead>
      {isError && (
        <p className="notice is-warn" role="status"><Icon name="alert" />{t("settings.refetchFailed")}
          <button type="button" className="btn btn-sm" onClick={() => refetch()}>{t("retry")}</button></p>
      )}
      {conflict && (
        <div className="notice is-warn conflict" role="alert">
          <Icon name="alert" /><span>{t("settings.conflict")}</span>
          <span className="notice-actions">
            <button type="button" className="btn btn-sm" onClick={discard}>{t("settings.conflictReload")}</button>
            <button type="button" className="btn btn-sm btn-quiet" onClick={() => { setSeenServer(server); reveal(Object.keys(draft)[0]); }}>
              {t("settings.conflictReview")}
            </button>
          </span>
        </div>
      )}
      {afterSave && (
        <div className="notice is-info" role="status">
          <Icon name="rotateCw" />
          {afterSave.kind === "off"
            ? <span>{t("settings.offSaved")}</span>
            : <span>{t("settings.portSaved")} <a className="mono" href={urlFor(afterSave.port)}>{urlFor(afterSave.port)}</a></span>}
          <button type="button" className="btn btn-sm btn-quiet" aria-label={t("toast.close")} onClick={() => setAfterSave(null)}><Icon name="x" /></button>
        </div>
      )}
      <div className="settings-layout">
      <div className="view-tabs settings-tabs" role="tablist" aria-label={t("settings.tabs")}>
        {tabs.map((x, i) => {
          const n = countIn(x);
          const selected = !q && x.id === current;
          return (
            <button key={x.id} type="button" role="tab" id={`settings-tab-${x.id}`} aria-controls="settings-panel"
                    aria-selected={selected} tabIndex={x.id === current ? 0 : -1}
                    className={`view-tab${selected ? " is-selected" : ""}`}
                    onClick={() => { setQuery(""); pickTab(x.id); }} onKeyDown={(e) => moveTab(e, i)}>
              <Icon name={x.icon} />
              {t.tab(x.id)}
              {n > 0 && <span className={`dot-count${errorIn(x) ? " is-error" : ""}`} aria-label={`${n}`}>{n}</span>}
            </button>
          );
        })}
      </div>

        {q ? (
          <div className="settings" aria-live="polite">
            {resultCount === 0 ? (
              <div className="empty-state">
                <Icon name="search" />{t("settings.noMatch", { q })}
                <button type="button" className="btn btn-sm" onClick={() => setQuery("")}>{t("settings.clearSearch")}</button>
              </div>
            ) : (
              <>
                <p className="results-count">{t("settings.results", { n: resultCount })}</p>
                {integrations}
                {results.map((r) => (
                  <section key={r.tab.id} className="card group" aria-label={t.tab(r.tab.id)}>
                    <header className="group-head">
                      <h2 className="card-title"><Icon name={r.tab.icon} />{t.tab(r.tab.id)}</h2>
                    </header>
                    {r.specs.map((s) => r.tab.id === "market" ?
                      <button key={s.path} type="button" className="market-result row-name row-jump"
                              onClick={() => reveal(s.path)}>{t.setting(s.path)}<Icon name="arrowRight" /></button>
                      : row(s, { jump: r.tab.id, showPath: true }))}
                    {r.tab.id === "device" && showPermission && <ControlPermission />}
                  </section>
                ))}
              </>
            )}
          </div>
        ) : (
          <section id="settings-panel" role="tabpanel" aria-labelledby={`settings-tab-${current}`} className="settings">
            {integrations}
            {shown.id === "general" && <Updates />}
            {(items.length > 0 || shown.advanced.length > 0) && <div className="card group">
              {shown.id === "market" ? <>
                {items.filter((s) => !META[s.path]?.dependsOn).map((s) => row(s))}
                <MarketSettings specs={items} {...{ values, server, draft, errors, setValue, saving, focusPath }} names={data.market_names} />
              </> : items.map((s) => row(s))}
              {shown.id === "device" && <ControlPermission />}
              {shown.advanced.length > 0 && (
                <div className={`advanced${openAdv ? " is-open" : ""}`}>
                  <button type="button" className="advanced-toggle" aria-expanded={openAdv} aria-controls={`advanced-${shown.id}`}
                          onClick={() => setAdvanced((a) => ({ ...a, [current]: !openAdv }))}>
                    <Icon name="chevronRight" />{t("settings.advanced")}
                    <span className="muted">{shown.advanced.length}</span>
                  </button>
                  <div id={`advanced-${shown.id}`} hidden={!openAdv}>
                    <p className="advanced-warn"><Icon name="alert" />{t("settings.advancedWarn")}</p>
                    {shown.advanced.map((s) => row(s, { showPath: true }))}
                  </div>
                </div>
              )}
            </div>}
          </section>
        )}
      </div>

      <div className={`action-bar${dirty ? " is-dirty" : ""}`}>
        <span className="action-status">
          {dirty && <><span className="dirty-dot" aria-hidden="true" />{t("settings.changes", { n: Object.keys(draft).length })}</>}
          {problemCount > 0 && <span className="error-text" role="alert"><Icon name="alert" />{t("settings.invalidBlock")}</span>}
          {fieldErrors.length > 0 && (
            <button type="button" className="btn btn-sm btn-quiet error-text" onClick={() => reveal(fieldErrors[0])}>
              <Icon name="alert" />{t("settings.problems", { n: fieldErrors.length })} · {t("settings.fixFirst")}
            </button>
          )}
          {errors._ && <span className="error-text" role="alert">{t.error(errors._)}</span>}
        </span>
        <span className="action-buttons">
          <button type="button" className="btn" disabled={!dirty || saving} onClick={discard}>{t("settings.discard")}</button>
          <button type="button" className="btn btn-primary" disabled={!dirty || saving || problemCount > 0} onClick={save}>
            <Icon name="check" />{t("settings.save")}
          </button>
        </span>
      </div>
      {dialog && <ConfirmDialog title={dialog.title} buttons={dialog.buttons} danger={dialog.danger}><p>{dialog.body}</p></ConfirmDialog>}
    </>
  );
}

