import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { readJson, sendJson } from "../../shared/api/client.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { PageHead } from "../../shared/ui/PageHead.jsx";
import { Skeleton } from "../../shared/ui/Skeleton.jsx";
import { useToast } from "../../shared/ui/Toast.jsx";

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

export default function SettingsPage() {
  const qc = useQueryClient();
  const toast = useToast();
  const { data, isError } = useQuery({
    queryKey: ["settings"],
    queryFn: () => readJson("api/settings"),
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
      const r = await sendJson("PUT", "api/settings", { values: draft });
      const body = r.body;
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
