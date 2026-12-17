import { blockedFolder } from "./navigation.js";
import AppPicker, { useMissingApps } from "./AppPicker.jsx";
import { isFolder, transferKey } from "./folderTransfer.js";
import FolderEditor from "./FolderEditor.jsx";
import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useLive } from "./live.jsx";
import { Icon, ModelHint, PageHead, Skeleton, getJson, useToast } from "./ui.jsx";
import { useT } from "./i18n.jsx";

const api = async (method, path, body) => {
  const r = await fetch(path, {
    method,
    headers: { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  return { ok: r.ok, status: r.status, body: await r.json() };
};

const sameJson = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const NONE = "none";

// "page:3" -> ["page", "3"]
const split = (v) => {
  const i = (v || NONE).indexOf(":");
  return i < 0 ? [v || NONE, ""] : [v.slice(0, i), v.slice(i + 1)];
};

function ActionPicker({ slot, value, deck, onChange, disabled }) {
  const t = useT();
  const rotation = slot.endsWith(":left") || slot.endsWith(":right");
  const [base, arg] = split(value?.type === "app" ? "app" : value);
  const specs = deck.actions.filter((a) => !rotation || a.directional);
  const profileOptions = deck.profiles.items.map((p) => ({ id: `profile:${p.id}`, label: t("action.profileOption", { name: p.name }) }));
  const options = value?.type === "app" ? [{ id: "app", label: value.name }] : [];
  for (const a of specs) {
    if (a.id === "profile") {
      if (!rotation) options.push(...profileOptions);
    } else if (a.id === NONE && slot.startsWith("btn:")) {
      options.push({ id: "", label: t("profiles.pageDefault") }, { id: a.id, label: t.action(a.id, a.label) });
    } else options.push({ id: a.prefix ? a.id + ":" : a.id, label: t.action(a.id, a.label) });
  }
  const current = base === "profile" ? value : specs.find((a) => a.id === base)?.prefix ? base + ":" : base;
  const spec = deck.actions.find((a) => a.id === base);
  return (
    <span className="picker">
      <select
        aria-label={slot}
        disabled={disabled}
        value={slot.startsWith("btn:") && !value ? "" : current}
        onChange={(e) => onChange(e.target.value.endsWith(":") && e.target.value !== "profile:" ? e.target.value + (arg || "1") : e.target.value)}
      >
        {options.map((o) => (
          <option key={o.id} value={o.id}>{o.label}</option>
        ))}
      </select>
      {spec?.prefix && base !== "profile" && (
        <input
          type="number"
          min={1}
          aria-label={t("profiles.number", { slot: slotName(slot, t) })}
          disabled={disabled}
          value={arg}
          onChange={(e) => onChange(`${base}:${e.target.value}`)}
        />
      )}
    </span>
  );
}

const KNOB_PARTS = ["left", "press", "right"];
const IDENTITY = Array.from({ length: 14 }, (_, i) => i);
const isSet = (v) => !!v && v !== "none";
const WIDE_KEY = 13; // 마지막 줄 오른쪽 두 칸은 하나의 넓은 화면(작은 창)

// 사람이 읽는 슬롯 이름: "knob:0:left" -> "Knob 1 · turn left"
function slotName(slot, t) {
  const [kind, a, b] = slot.split(":");
  const n = Number(a) + 1;
  if (kind === "btn") return t(Number(a) === WIDE_KEY ? "slot.keyWide" : "slot.key", { n });
  if (kind === "phys") return t("slot.button", { n });
  if (kind === "knob") return t("slot.knobPart", { n, part: [...KNOB_PARTS, "rotate"].includes(b) ? t(`part.${b}`) : b });
  return slot;
}

// 지정된 기능의 짧은 이름 (없음이면 null)
function actionName(value, deck, t) {
  if (value?.type === "app") return value.name;
  if (!value || value === NONE) return null;
  const [base, arg] = split(value);
  if (base === "profile") return t("action.profileChip", { name: deck.profiles.items.find((p) => p.id === arg)?.name ?? arg });
  const spec = deck.actions.find((a) => a.id === base);
  if (!spec) return value;
  const label = t.action(spec.id, spec.label);
  return spec.prefix ? t.actionWithArg(spec.id, label, arg) : label;
}

// 장치가 지금 그린 원래 버튼의 한 줄 글자 (기기 언어 그대로, 그림만 있는 칸은 null)
function screenLabel(screen, slot) {
  const k = screen?.keys?.find((x) => x.slot === slot);
  if (!k) return null;
  const text = [k.header, k.title].filter(Boolean).join(" ").trim() || k.sub;
  return text || null;
}

function Cap({ value, deck }) {
  const t = useT();
  const name = actionName(value, deck, t);
  return name ? <span className="keycap" title={name}>{name}</span> : null;
}

// ---- 노브 회전: 기능 하나 = 왼쪽(내림) + 오른쪽(올림) 한 쌍 ----
// 저장되는 데이터는 그대로 knob:k:left / knob:k:right (예: volume_down / volume_up). 화면에서만 쌍으로 묶는다.
const PAIR_SUFFIXES = [["_down", "_up"], ["_previous", "_next"], ["_prev", "_next"]]; // [내림(왼쪽), 올림(오른쪽)]

// deck.actions 에서 회전에 쓸 수 있는 기능을 찾는다: 방향 기능 중 이름이 쌍을 이루는 것, 짝이 없는 것은 단독으로
function rotationFunctions(deck) {
  const dir = deck.actions.filter((a) => a.directional && !a.prefix && a.id !== NONE).map((a) => a.id);
  const ids = new Set(dir);
  const used = new Set();
  const out = [];
  for (const id of dir) {
    for (const [lo, hi] of PAIR_SUFFIXES) {
      if (!id.endsWith(hi)) continue;
      const base = id.slice(0, -hi.length);
      const down = base + lo;
      if (ids.has(down) && !used.has(down) && !used.has(id)) {
        out.push({ id: base, left: down, right: id });
        used.add(down).add(id);
        break;
      }
    }
  }
  for (const id of dir) if (!used.has(id)) out.push({ id, left: id, right: id, single: true }); // 짝 없음: 양쪽 같은 기능
  return out;
}

function rotationLabel(fn, deck, t) {
  if (fn.single) return t("rotate.both", { label: t.action(fn.id, deck.actions.find((a) => a.id === fn.id)?.label ?? fn.id) });
  const up = deck.actions.find((a) => a.id === fn.right);
  return t.rotation(fn.id, up ? up.label.replace(/\s+(up|next|down|previous)$/i, "") : fn.id);
}

// 지금 저장된 왼쪽/오른쪽 지정이 어떤 회전 기능인지: 기능 | "none" | "custom"
function currentRotation(k, view, fns) {
  const left = view.global[`knob:${k}:left`] || NONE;
  const right = view.global[`knob:${k}:right`] || NONE;
  if (left === NONE && right === NONE) return { kind: "none", left, right };
  const fn = fns.find((f) => f.left === left && f.right === right);
  return fn ? { kind: "fn", fn, left, right } : { kind: "custom", left, right };
}

function rotationName(cur, deck, t) {
  if (cur.kind === "none") return null;
  return cur.kind === "fn" ? rotationLabel(cur.fn, deck, t) : t("rotate.customShort");
}

function RotatePicker({ k, view, deck, onChangeMany }) {
  const t = useT();
  const fns = rotationFunctions(deck);
  const cur = currentRotation(k, view, fns);
  const none = (v) => actionName(v, deck, t) ?? t("profiles.none");
  const value = cur.kind === "fn" ? cur.fn.id : cur.kind;
  const pick = (id) => {
    if (id === "custom") return; // 직접 지정 상태는 그대로 둔다 (조용히 바꾸지 않는다)
    const fn = fns.find((f) => f.id === id);
    onChangeMany({ [`knob:${k}:left`]: fn ? fn.left : NONE, [`knob:${k}:right`]: fn ? fn.right : NONE });
  };
  return (
    <span className="picker">
      <select aria-label={slotName(`knob:${k}:rotate`, t)} value={value} onChange={(e) => pick(e.target.value)}>
        <option value="none">{t("profiles.none")}</option>
        {fns.map((f) => <option key={f.id} value={f.id}>{rotationLabel(f, deck, t)}</option>)}
        {cur.kind === "custom" && (
          <option value="custom">{t("rotate.custom", { left: none(cur.left), right: none(cur.right) })}</option>
        )}
      </select>
    </span>
  );
}

function Knob({ k, view, deck, selected, onSelect }) {
  const t = useT();
  const rotate = `knob:${k}:rotate`;
  const rotSel = selected === rotate;
  const turn = (icon) => (
    <button type="button" className={`knob-part knob-turn${rotSel ? " is-selected" : ""}`}
            aria-label={slotName(rotate, t)} aria-pressed={rotSel} onClick={() => onSelect(rotate)}>
      <Icon name={icon} />
    </button>
  );
  const press = `knob:${k}:press`;
  const rotName = rotationName(currentRotation(k, view, rotationFunctions(deck)), deck, t);
  return (
    <div className="knob">
      <div className="knob-row">
        {turn("rotateCcw")}
        <button type="button" className={`knob-part knob-dial${selected === press ? " is-selected" : ""}`}
                aria-label={slotName(press, t)} aria-pressed={selected === press} onClick={() => onSelect(press)} />
        {turn("rotateCw")}
      </div>
      <span className="knob-name">{t("slot.knob", { n: k + 1 })}</span>
      <span className="knob-caps">
        {rotName && <span className="keycap" title={rotName}>{rotName}</span>}
        <Cap value={view.global[press]} deck={deck} />
      </span>
    </div>
  );
}

function Inspector({ selected, view, deck, onChange, onChangeMany, onSelect, screen, onSwap, canDrop }) {
  const t = useT();
  const [kind, idx] = selected.split(":");
  const shared = kind === "phys" || kind === "knob";
  const slots = kind === "knob" ? [`knob:${idx}:rotate`, `knob:${idx}:press`] : [selected];
  const title = kind === "knob" ? t("slot.knob", { n: Number(idx) + 1 }) : slotName(selected, t);
  const app = view.assignments[selected]?.type === "app" ? view.assignments[selected] : null;
  const missing = useMissingApps([app]);
  const valueOf = (slot) => (shared ? view.global[slot] : view.assignments[slot]);
  return (
    <aside className="card inspector" aria-label={t("profiles.selectedInput")}>
      <div className="inspector-head">
        <h2 className="inspector-title">{title}</h2>
        <span className="inspector-scope">{t("profiles.scopeProfile")}</span>
      </div>
      {slots.map((slot) => (
        <div key={slot} className={`assign${slots.length > 1 && slot === selected ? " is-selected" : ""}`}>
          {slots.length > 1 && (
            <button type="button" className="assign-label" onClick={() => onSelect(slot)}>
              {t(`partTitle.${slot.split(":")[2]}`)}
            </button>
          )}
          {slot.endsWith(":rotate")
            ? <>
                <RotatePicker k={Number(idx)} view={view} deck={deck} onChangeMany={onChangeMany} />
                <span className="rotate-hint">{t("rotate.hint")}</span>
              </>
            : <ActionPicker slot={slot} value={valueOf(slot)} deck={deck} onChange={(v) => onChange(slot, v)} />}
        </div>
      ))}
      {kind === "btn" && Number(idx) < WIDE_KEY && <div>
        {missing.includes(app?.path) && <span className="error-text">{t("apps.missing")}</span>}
        <AppPicker key={selected} app={app} pages={view.assignments} onPick={v => onChange(selected, v)} />
      </div>}
      {kind === "btn" && IDENTITY.some((j) => canDrop(Number(idx), j)) && (
        <label className="swap">
          <span>{t("profiles.swapWith")}</span>
          <span className="picker">
            <select value="" onChange={(e) => e.target.value !== "" && onSwap(Number(idx), Number(e.target.value))}>
              <option value="">—</option>
              {IDENTITY.filter((j) => canDrop(Number(idx), j)).map((j) => (
                <option key={j} value={j}>{slotName(`btn:${j}`, t)}</option>
              ))}
            </select>
          </span>
        </label>
      )}
      {kind === "btn" && !actionName(valueOf(selected), deck, t) && (
        <div className="page-default">
          <p>
            {t("profiles.pageDefault")}
            {screen?.page != null && (screenLabel(screen, selected)
              ? <> · {t("profiles.nowShowing", { label: screenLabel(screen, selected), page: screen.page_name || screen.page })}</>
              : <> · {t("profiles.onPage", { page: screen.page_name || screen.page })}</>)}
          </p>
          <p className="muted">{t("profiles.pageDefaultNote")}</p>
        </div>
      )}
    </aside>
  );
}

function ConfirmDialog({ title, children, buttons, danger }) {
  const ref = React.useRef(null);
  React.useEffect(() => { ref.current?.focus(); }, []);
  const cancel = buttons[buttons.length - 1];
  return (
    <div className="dialog-overlay" onMouseDown={(e) => e.target === e.currentTarget && cancel.onClick()}>
      <div ref={ref} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} className="dialog"
           onKeyDown={(e) => e.key === "Escape" && cancel.onClick()}>
        <h3>{title}</h3>
        {children}
        <div className="dialog-buttons">
          {buttons.map((b, i) => (
            <button key={b.label} type="button" disabled={b.disabled} className={`btn${i === 0 ? (danger ? " btn-danger-solid" : " btn-primary") : ""}`} onClick={b.onClick}>{b.label}</button>
          ))}
        </div>
      </div>
    </div>
  );
}

// 삭제한 프로필: 프로필 동작 옆의 버튼에서 펼쳐 보는 작은 패널 (휴지통이 비면 버튼도 숨긴다)
function DeletedProfiles({ items, max, onRestore, onPurge }) {
  const t = useT();
  const [open, setOpen] = React.useState(false);
  const ref = React.useRef(null);
  React.useEffect(() => {
    if (!open) return;
    const away = (e) => { if (!ref.current?.contains(e.target)) setOpen(false); };
    const esc = (e) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  return (
    <div className="deleted-profiles" ref={ref}>
      <button type="button" className={`btn btn-quiet${open ? " is-open" : ""}`} aria-expanded={open} aria-controls="deleted-profiles-panel"
              onClick={() => setOpen(!open)}>
        <Icon name="rotateCcw" />{t("profiles.trash")}<span className="count">{items.length}</span>
      </button>
      {open && (
        <div id="deleted-profiles-panel" className="card deleted-panel" role="region" aria-label={t("profiles.trash")}>
          <div className="deleted-head">
            <strong>{t("profiles.trash")}</strong>
            <span className="muted">{t("profiles.trashCount", { n: items.length, max })}</span>
          </div>
          <p className="deleted-note">{t("profiles.trashNote", { max })}</p>
          <ul className="deleted-list">
            {items.map((p) => (
              <li key={p.id} className="trash-row">
                <span className="deleted-name">{p.name}</span>
                <span className="actions">
                  <button type="button" className="btn btn-sm" onClick={() => onRestore(p)}><Icon name="rotateCcw" />{t("profiles.restore")}</button>
                  <button type="button" className="btn btn-sm btn-quiet btn-danger" aria-label={`${t("profiles.deletePermanently")} · ${p.name}`}
                          title={t("profiles.deletePermanently")} onClick={() => onPurge(p)}><Icon name="trash" /></button>
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

export default function Profiles() {
  const qc = useQueryClient();
  const t = useT();
  const toast = useToast();
  const { live } = useLive();
  const { data: deck, isError } = useQuery({
    queryKey: ["deck"],
    queryFn: () => getJson("api/deck"),
  });
  // 장치가 지금 보여 주는 페이지의 원래 버튼 글자 (읽기 전용). live.jsx 가 장치 상태가 바뀔 때마다 다시 읽게 한다
  const { data: screen } = useQuery({
    queryKey: ["deck-screen"],
    queryFn: () => getJson("api/deck/screen"),
    refetchInterval: 3000, // 페이지 이동 직후 그리기가 조금 늦게 끝나는 경우를 따라잡는다
  });
  const [drag, setDrag] = React.useState(null); // { from, over }
  const [editId, setEditId] = React.useState(null); // 편집 중인 프로필 (장치의 활성 프로필과 별개)
  const [draft, setDraft] = React.useState(null); // 저장 전 초안: Save 전에는 장치에 적용되지 않는다
  const [errors, setErrors] = React.useState({});
  const [renaming, setRenaming] = React.useState(false); // 편집 중인 프로필 탭을 그 자리에서 이름 입력칸으로
  const [nameDraft, setNameDraft] = React.useState("");
  const [saving, setSaving] = React.useState(false);
  const setNotice = (msg) => msg && toast(msg, "error"); // 오류는 토스트로 (성공 알림은 각 동작에서)
  const [dialog, setDialog] = React.useState(null);
  const [selected, setSelected] = React.useState("btn:0"); // 화면에서 고른 입력 (표시용)
  const [brokenIcons, setBrokenIcons] = React.useState({}); // 못 받은 그림 주소 → 글자 칸으로
  // 홈 화면 배치와 키·버튼·노브 지정은 서로 다른 일이라 한 번에 하나만 보여 준다 (초안은 함께 유지)
  const [tab, setTab] = React.useState(() => sessionStorage.getItem("opendeck.profileTab") || "home");
  const pickTab = (id) => { setTab(id); sessionStorage.setItem("opendeck.profileTab", id); };

  const serverProfile = deck && deck.profiles.items.find((p) => p.id === editId);
  // 처음 열 때 한 번만 활성 프로필을 편집 대상으로 고른다 (이후 장치가 전환해도 따라가지 않는다)
  React.useEffect(() => {
    if (deck && editId === null) setEditId(deck.profiles.active);
  }, [deck, editId]);
  React.useEffect(() => {
    if (deck && editId !== null && !serverProfile) {  // 편집 중인 프로필이 삭제된 경우에만 이동
      setEditId(deck.profiles.items[0].id);
      setDraft(null);
    }
  }, [deck, editId, serverProfile]);

  const physical = serverProfile?.physical;
  const dirty = !!draft && !!deck && !!serverProfile &&
    (!sameJson(draft.assignments, serverProfile.assignments) || !sameJson(draft.global, physical) ||
      (draft.trash && !sameJson(draft.trash, serverProfile.folder_trash || [])) ||
      (!!draft.pages && !sameJson(draft.pages, serverProfile.home_pages)));
  React.useEffect(() => {
    if (!dirty) return;
    const h = (e) => { e.preventDefault(); e.returnValue = ""; };
    window.addEventListener("beforeunload", h);
    return () => window.removeEventListener("beforeunload", h);
  }, [dirty]);

  const head = <PageHead title={t("profiles.title")} subtitle={t("profiles.subtitle")} />;
  if (isError && !deck) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!deck || !serverProfile) return <>{head}<Skeleton /></>;
  const view = draft || { assignments: serverProfile.assignments, global: physical };
  const refresh = (state) => qc.setQueryData(["deck"], state);
  const extra = deck.model.extra_inputs;
  const activeId = live?.active_profile ?? deck.profiles.active;

  const setSlot = (slot, v) => {
    setNotice("");
    const base = draft || { assignments: { ...serverProfile.assignments }, global: { ...physical } };
    const isGlobal = slot.startsWith("phys:") || slot.startsWith("knob:");
    if (isGlobal) return setDraft({ ...base, global: { ...base.global, [slot]: v } });
    const assignments = { ...base.assignments };
    if (v) assignments[slot] = v;
    else delete assignments[slot];
    setDraft({ ...base, assignments });
  };
  // 노브 회전처럼 여러 물리 입력(knob:/phys:)을 한 번의 편집으로 바꾼다 (되돌리기·저장도 한 번에)
  const setSlots = (updates) => {
    setNotice("");
    const base = draft || { assignments: { ...serverProfile.assignments }, global: { ...physical } };
    setDraft({ ...base, global: { ...base.global, ...updates } });
  };

  const blocked = blockedFolder(view.pages || serverProfile.home_pages, view.assignments, view.global, extra);
  const save = async () => {
    if (blocked) return false;
    setSaving(true);
    const r = await api("PUT", "api/deck/assignments", {
      profile_id: editId,
      assignments: sameJson(view.assignments, serverProfile.assignments) ? undefined : view.assignments,
      home_pages: view.pages && identifyFolders(view.pages),
      folder_trash: view.trash,
      global_assignments: extra ? Object.fromEntries(Object.entries(view.global).filter(([k, v]) => physical[k] !== v)) : {},
    }).catch(() => ({ ok: false, body: { error: t("serverUnreachable") } }));
    setSaving(false);
    if (r.ok) {
      refresh(r.body);
      setDraft(null);
      setErrors({});
      toast(t(editId !== activeId ? "profiles.savedInactive" : live?.connected ? "profiles.saved" : "profiles.savedOffline"));
      return true;
    }
    setErrors(r.body.errors || { _: r.body.message || r.body.error });
    toast(t.error(r.body.message || r.body.error) || t("serverUnreachable"), "error");
    return false;
  };
  const discard = () => { setDraft(null); setErrors({}); };

  const selectProfile = (id) => {
    if (id === editId) return;
    setRenaming(false);
    if (!dirty) { setEditId(id); setDraft(null); setErrors({}); return; }
    setDialog({
      title: t("dialog.unsavedTitle"),
      body: blocked ? t("home.noExit", blocked) : t("dialog.unsavedBody", { name: serverProfile.name }),
      buttons: [
        { label: t("dialog.save"), disabled: !!blocked, onClick: async () => { if (await save()) { setEditId(id); } setDialog(null); } },
        { label: t("dialog.discard"), onClick: () => { discard(); setEditId(id); setDialog(null); } },
        { label: t("dialog.cancel"), onClick: () => setDialog(null) },
      ],
    });
  };

  const act = async (method, path, body, okMsg) => {
    const r = await api(method, path, body).catch(() => ({ ok: false, body: { error: t("serverUnreachable") } }));
    if (r.ok) {
      refresh(r.body.profiles ? r.body : (await api("GET", "api/deck")).body);
      if (okMsg) toast(typeof okMsg === "function" ? okMsg(r.body) : okMsg);
    } else setNotice(t.error(r.body.message || r.body.error));
    return r;
  };
  const create = (source) =>
    act("POST", "api/profiles", { name: undefined, source }, (b) => t("profiles.created", { name: b.profile?.name ?? "" }))
      .then((r) => r.ok && selectProfile(r.body.profile.id));
  const startRename = () => { setNameDraft(serverProfile.name); setRenaming(true); };
  const commitRename = async () => {
    const name = nameDraft.trim();
    if (!name) { toast(t("profiles.nameEmpty"), "error"); return; }
    if (name === serverProfile.name) { setRenaming(false); return; }
    const r = await act("POST", `api/profiles/${editId}/rename`, { name }, t("profiles.renamed", { name }));
    if (r.ok) setRenaming(false);
  };
  const remove = async (id) => {
    const plan = (await api("GET", `api/profiles/${id}/delete-plan`)).body;
    const lines = [];
    if (plan.assigned?.length) lines.push(t("dialog.assigned", { slots: plan.assigned.map((k) => slotName(k, t)).join(", ") }));
    if (plan.trash_full) lines.push(t("dialog.trashFull", { name: plan.oldest }));
    const doDelete = async () => {
      setDialog(null);
      const gone = deck.profiles.items.find((p) => p.id === id)?.name ?? id;
      const r = await act("DELETE", `api/profiles/${id}${plan.trash_full ? "?confirm_trash_full=1" : ""}`, undefined, t("profiles.deleted", { name: gone }));
      if (r.ok && id === editId) { setDraft(null); setEditId(r.body.profiles.items[0].id); }
    };
    setDialog({
      title: t("dialog.deleteTitle", { name: deck.profiles.items.find((p) => p.id === id)?.name }),
      body: lines.length ? lines.join(" ") : t("dialog.toTrash"),
      danger: true,
      buttons: [{ label: t("dialog.delete"), onClick: doDelete }, { label: t("dialog.cancel"), onClick: () => setDialog(null) }],
    });
  };
  const atLimit = deck.profiles.items.length >= deck.profiles.max_active;

  const sel = !extra && !selected.startsWith("btn:") ? "btn:0" : selected;
  // ---- 키 끌어 옮기기: 두 키의 지정 기능을 맞바꾼다. 덱이 홈 화면이면 홈 바로 가기 자리도 함께 ----
  const onHome = editId !== activeId || !screen?.page;
  const pages = view.pages || serverProfile.home_pages;
  const home = pages[0];
  const iconMap = onHome && view.iconMap ? view.iconMap : IDENTITY;
  const movable = (i) => isSet(view.assignments[`btn:${i}`]) || (onHome && i < 10 && !!home[i]);
  const canDrop = (a, b) =>
    !(a === WIDE_KEY && view.assignments[`btn:${b}`]?.type === "app") &&
    !(b === WIDE_KEY && view.assignments[`btn:${a}`]?.type === "app") &&
    a !== b && a != null && (isSet(view.assignments[`btn:${a}`]) || isSet(view.assignments[`btn:${b}`]) ||
      (onHome && a < 10 && b < 10 && (!!home[a] || !!home[b])));
  const swapKeys = (a, b) => {
    if (!canDrop(a, b)) return;
    const base = draft || { assignments: { ...serverProfile.assignments }, global: { ...physical } };
    const A = `btn:${a}`, B = `btn:${b}`;
    const assignments = { ...base.assignments };
    const va = assignments[A], vb = assignments[B];
    delete assignments[A];
    delete assignments[B];
    if (vb !== undefined) assignments[A] = vb;
    if (va !== undefined) assignments[B] = va;
    const next = { ...base, assignments };
    if (onHome && a < 10 && b < 10) {
      const h = [...home];
      [h[a], h[b]] = [h[b], h[a]];
      const m = [...(base.iconMap || IDENTITY)];
      [m[a], m[b]] = [m[b], m[a]];
      next.pages = [h, ...pages.slice(1)];
      next.iconMap = m;
    }
    setDraft(next);
    setSelected(B);
  };
  const dropKey = (from, to) => {
    if (!canDrop(from, to)) return;
    if (onHome && isFolder(home[to]) && !view.assignments[`btn:${to}`]) {
      if (view.assignments[`btn:${from}`]) return setNotice(t("home.assigned"));
      const result = transferKey(pages, [], 0, from, to);
      if (result?.error) return setNotice(t(result.error));
      if (result) setDraft({ ...view, pages: result.pages });
      return;
    }
    swapKeys(from, to);
  };
  const endDrag = () => setDrag(null);

  const keyButton = (i) => {
    const slot = `btn:${i}`;
    const from = iconMap[i]; // 저장 전 미리보기: 옮겨 온 키의 그림을 보여 준다
    const assigned = view.assignments[slot] === NONE ? t("profiles.none") : actionName(view.assignments[slot], deck, t);
    const shortcut = onHome && i < 10;
    const label = assigned || (shortcut ? home[i]?.name || (home[i] && t("home." + home[i])) : screenLabel(screen, `btn:${from}`)) || t("profiles.pageDefault");
    // 장치가 지금 이 칸에 보여 주는 그림 (칸 내용이 바뀔 때만 rev 가 바뀌어 다시 받는다)
    const k = screen?.keys?.find((x) => x.slot === `btn:${from}`);
    const appIcon = view.assignments[slot]?.icon || (shortcut && !assigned && home[i]?.type === "app" && home[i].icon);
    const src = appIcon ? "data:image/png;base64," + appIcon : editId === activeId && (!shortcut || k?.title === label) && k?.icon ? `api/deck/screen/icon/${from}.png?rev=${k.rev}` : null;
    const icon = src && !brokenIcons[src];
    const canMove = movable(i);
    const dropOk = drag && canDrop(drag.from, i);
    return (
      <button key={slot} type="button"
              className={`key${i === WIDE_KEY ? " is-wide" : ""}${sel === slot ? " is-selected" : ""}${icon ? " has-icon" : ""}${canMove ? " is-movable" : ""}${drag?.from === i ? " is-dragging" : ""}${drag && drag.over === i && dropOk ? " is-drop-target" : ""}${drag && !dropOk && drag.from !== i ? " is-drop-blocked" : ""}`}
              aria-label={`${slotName(slot, t)} · ${label}`} aria-pressed={sel === slot} onClick={() => setSelected(slot)}
              draggable={canMove}
              onDragStart={(e) => { e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", String(i)); setDrag({ from: i, over: null }); }}
              onDragEnter={(e) => { if (dropOk) { e.preventDefault(); setDrag((d) => d && { ...d, over: i }); } }}
              onDragOver={(e) => { if (dropOk) { e.preventDefault(); e.dataTransfer.dropEffect = "move"; } }}
              onDragLeave={() => setDrag((d) => (d && d.over === i ? { ...d, over: null } : d))}
              onDrop={(e) => { e.preventDefault(); if (drag) dropKey(drag.from, i); endDrag(); }}
              onDragEnd={endDrag}>
        {icon && <img className="key-icon" src={src} alt="" draggable={false}
                      onError={() => setBrokenIcons((b) => ({ ...b, [src]: true }))} />}
        <span className="key-num">{i === WIDE_KEY && !icon ? t("profiles.wideShort", { n: i + 1 }) : i + 1}</span>
        {assigned
          ? <Cap value={view.assignments[slot]} deck={deck} />
          : !icon && <span className="key-default" title={label}>{label}</span>}
      </button>
    );
  };

  return (
    <>
      <PageHead title={t("profiles.title")} subtitle={t("profiles.subtitle")}>
        <div className="page-meta">
          <span className="chip"><Icon name="cpu" />{deck.model.model}<span className="muted">{t.option("model_source", deck.model.source)}</span></span>
          {live && <span className="chip"><Icon name="hash" />{t("profiles.page")} <b className="mono">{live.page}</b></span>}
          {live && (
            <span className={`chip${live.connected ? " is-on" : ""}`}>
              <span className={`lamp${live.connected ? " is-on" : ""}`} aria-hidden="true" />
              {t(live.connected ? "profiles.connected" : "profiles.disconnected")}
            </span>
          )}
        </div>
      </PageHead>
      <ModelHint model={deck.model.model} source={deck.model.source} />

      <div className="toolbar">
        <div className="profile-tabs" role="group" aria-label={t("profiles.list")}>
          {deck.profiles.items.map((p) => (
            renaming && p.id === editId ? (
              <form key={p.id} className="profile-tab is-selected is-editing" onSubmit={(e) => { e.preventDefault(); commitRename(); }}>
                <input
                  autoFocus
                  className="rename-input"
                  aria-label={t("profiles.renameAction", { name: p.name })}
                  title={t("profiles.renameHint")}
                  value={nameDraft}
                  maxLength={32}
                  size={Math.max(4, nameDraft.length + 1)}
                  onFocus={(e) => e.target.select()}
                  onChange={(e) => setNameDraft(e.target.value)}
                  onKeyDown={(e) => { if (e.key === "Escape") { e.preventDefault(); setRenaming(false); } }}
                  onBlur={commitRename}
                />
                <button type="submit" className="tab-icon" aria-label={t("dialog.save")} onMouseDown={(e) => e.preventDefault()}><Icon name="check" /></button>
              </form>
            ) : (
              <button key={p.id} type="button" className={`profile-tab${p.id === editId ? " is-selected" : ""}`}
                      aria-pressed={p.id === editId} onClick={() => selectProfile(p.id)}
                      onDoubleClick={() => p.id === editId && startRename()}>
                {p.id === activeId && <span className="lamp is-on" aria-hidden="true" />}
                {p.name}
                {p.id === activeId && <span className="tab-note">{t("profiles.onDevice")}</span>}
              </button>
            )
          ))}
          <button type="button" className="profile-tab is-add" disabled={atLimit} title={atLimit ? t("profiles.atLimit") : ""} onClick={() => create()}>
            <Icon name="plus" />{t("profiles.new")}
          </button>
        </div>
        <div className="profile-actions">
          <button type="button" className="btn btn-quiet" onClick={startRename} disabled={renaming}><Icon name="pencil" />{t("profiles.rename")}</button>
          <button type="button" className="btn btn-quiet" disabled={atLimit} onClick={() => create(editId)}><Icon name="copy" />{t("profiles.duplicate")}</button>
          <button type="button" className="btn btn-quiet" disabled={editId === activeId}
                  onClick={() => act("POST", "api/profiles/switch", { id: editId }, t("profiles.activated", { name: serverProfile.name }))}>
            <Icon name="zap" />{t("profiles.makeActive")}
          </button>
          <button type="button" className="btn btn-quiet btn-danger" disabled={deck.profiles.items.length <= 1} onClick={() => remove(editId)}><Icon name="trash" />{t("profiles.delete")}</button>
          {deck.profiles.trash.length > 0 && (
            <DeletedProfiles items={deck.profiles.trash} max={deck.profiles.max_trash}
              onRestore={(p) => {
                if (atLimit) return setNotice(t("profiles.restoreLimit"));
                return act("POST", `api/profiles/${p.id}/restore`, undefined, t("profiles.restored"));
              }}
              onPurge={(p) => act("DELETE", `api/trash/${p.id}`, undefined, t("profiles.purged"))} />
          )}
        </div>
      </div>

      <div className="view-tabs" role="tablist" aria-label={t("profiles.inputsFor", { name: serverProfile.name })}>
        {[["home", "home", "profiles.tabHome"], ["inputs", "keyboard", "profiles.tabInputs"]].map(([id, icon, label]) => (
          <button key={id} type="button" role="tab" id={`tab-${id}`} aria-controls={`panel-${id}`} aria-selected={tab === id}
                  tabIndex={tab === id ? 0 : -1} className={`view-tab${tab === id ? " is-selected" : ""}`}
                  onClick={() => pickTab(id)}
                  onKeyDown={(e) => {
                    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
                    const next = id === "home" ? "inputs" : "home";
                    pickTab(next);
                    document.getElementById(`tab-${next}`)?.focus();
                  }}>
            <Icon name={icon} />{t(label)}
          </button>
        ))}
      </div>
      <p className="view-desc">{t(tab === "home" ? "profiles.tabHomeDesc" : "profiles.tabInputsDesc")}</p>

      <div role="tabpanel" id="panel-home" aria-labelledby="tab-home" hidden={tab !== "home"}>
      <FolderEditor key={editId} pages={pages} assignments={view.assignments}
                    assignmentLabel={i => actionName(view.assignments[`btn:${i}`], deck, t)}
                    onEditKey={i => { setSelected(`btn:${i}`); pickTab("inputs"); }}
                    saved={serverProfile.folder_trash || []} trash={view.trash ?? serverProfile.folder_trash ?? []}
                    emptied={view.emptied || []} onTrash={change => setDraft({ ...view, ...change })}
                    quickPages={view.quickPages}
                    onChange={(pages, created) => setDraft({
                      ...view, pages,
                      quickPages: created ? [...(view.quickPages || []), created] : view.quickPages,
                    })} />
      </div>
      <div role="tabpanel" id="panel-inputs" aria-labelledby="tab-inputs" hidden={tab !== "inputs"} className="editor">
        <section className="deck-wrap" aria-label={t("profiles.inputsFor", { name: serverProfile.name })}>
          <div className="section-label">
            <span>{t(onHome ? "profiles.homeKeys" : "profiles.displayKeys", { name: serverProfile.name })}</span>
            <span className="drag-hint"><Icon name="move" />{t(onHome ? "profiles.dragHintHome" : "profiles.dragHint")}</span>
          </div>
          <div className="deck">
            <div className="keys">{Array.from({ length: 14 }, (_, i) => keyButton(i))}</div>
            {extra && (
              <div className="extras">
                <div className="extras-group">
                  <span className="extras-label">{t("profiles.buttons")}</span>
                  <div className="extras-items">
                    {[0, 1].map((i) => {
                      const slot = `phys:${i}`;
                      return (
                        <button key={slot} type="button" className={`phys${sel === slot ? " is-selected" : ""}`}
                                aria-label={slotName(slot, t)} aria-pressed={sel === slot} onClick={() => setSelected(slot)}>
                          <span className="key-num">B{i + 1}</span>
                          <Cap value={view.global[slot]} deck={deck} />
                        </button>
                      );
                    })}
                  </div>
                </div>
                <div className="extras-group">
                  <span className="extras-label">{t("profiles.knobs")}</span>
                  <div className="extras-items">
                    {[0, 1, 2].map((k) => <Knob key={k} k={k} view={view} deck={deck} selected={sel} onSelect={setSelected} />)}
                  </div>
                </div>
              </div>
            )}
          </div>
          {!extra && <p className="deck-note">{t("profiles.d200xOnly")}</p>}
        </section>
        <Inspector selected={sel} view={view} deck={deck} onChange={setSlot} onChangeMany={setSlots} onSelect={setSelected} screen={screen}
                   onSwap={swapKeys} canDrop={canDrop} />
      </div>

      <div className={`action-bar${dirty ? " is-dirty" : ""}`}>
        <span className="action-status">
          {blocked && <span role="alert" className="error-text">{t("home.noExit", blocked)}</span>}
          {dirty ? <><span className="dirty-dot" aria-hidden="true" />{t("profiles.dirty")}</> : <span className="muted">{t("profiles.subtitle")}</span>}
          {Object.keys(errors).length > 0 && (
            <span className="errors" role="alert">
              {Object.entries(errors).map(([k, v]) => <span key={k} className="error-text"><Icon name="alert" />{k === "_" ? t.error(v) : `${slotName(k, t)}: ${t.error(v)}`}</span>)}
            </span>
          )}
        </span>
        <span className="action-buttons">
          <button type="button" className="btn" disabled={!dirty || saving} onClick={discard}>{t("profiles.discard")}</button>
          <button type="button" className="btn btn-primary" disabled={!dirty || saving || !!blocked} onClick={save}><Icon name="check" />{t("profiles.saveApply")}</button>
        </span>
      </div>

      {dialog && <ConfirmDialog title={dialog.title} buttons={dialog.buttons} danger={dialog.danger}><p>{dialog.body}</p></ConfirmDialog>}
    </>
  );
}

// Keep an identity through moves and renames, including folders that have
// never had a child restored. Duplicate actions discard the source identity.
function identifyFolders(pages) {
  return pages.map(row => row.map(key => key?.pages ? {
    ...key, restoreId: key.restoreId ?? crypto.getRandomValues(new Uint32Array(4)).join("-"),
    pages: identifyFolders(key.pages),
  } : key));
}
