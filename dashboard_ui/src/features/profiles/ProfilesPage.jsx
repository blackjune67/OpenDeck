import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { blockedFolder } from "../../domain/navigation.js";
import { displayContext, saveBody } from "../../domain/profileDraft.js";
import { locate, nearest as nearestPlace, sameView } from "../../domain/deckView.js";
import { deckIsThere, deviceOf, editorPlace, following, openPlace, openProfile, pin, relocate } from "../../domain/editorView.js";
import { conflict, reapply } from "../../domain/draftConflict.js";
import { draftChanges } from "../../domain/draftChanges.js";
import { changeText } from "./coverText.js";
import { sendJson } from "../../shared/api/client.js";
import { DECK_KEY, useDeck, useSyncedScreen } from "../../shared/deck/queries.js";
import { ModelHint } from "../../shared/deck/ModelHint.jsx";
import { useLive } from "../../shared/live/live.jsx";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { PageHead } from "../../shared/ui/PageHead.jsx";
import { Skeleton } from "../../shared/ui/Skeleton.jsx";
import { useToast } from "../../shared/ui/Toast.jsx";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import ProfileToolbar from "./ProfileToolbar.jsx";
import ConflictDialog from "./ConflictDialog.jsx";
import { actionName, slotName } from "../../shared/deck/slotLabels.js";
import { useProfileDraft } from "./useProfileDraft.js";
import DeckInputsTab from "./deck-inputs/DeckInputsTab.jsx";
import FolderEditor from "./home-editor/FolderEditor.jsx";

import { newId } from "../../shared/id/newId.js";

const api = sendJson;
const CONFLICTS = ["profile_changed", "profile_trashed", "profile_deleted", "profile_replaced"];
// The editor at the nearest place that exists in `pages`.
const nearest = (editor, pages) => ({ ...editor, ...nearestPlace(pages, editor.path, editor.page), selected: null });
const slotIndex = (selected) => (selected?.startsWith("btn:") && Number(selected.slice(4)) < 10 ? Number(selected.slice(4)) : 0);

// The profile screen. It keeps three things apart:
// - DeviceView: where the deck is (live events and deck reads), never changed here;
// - EditorView: where the user edits, following the deck or pinned to a place (editorView.js);
// - ProfileDraft: the edited profile's origin, save base and changes (useProfileDraft).
// Selecting a key, dragging, browsing folders or opening quick setup pins the place; device
// moves then only update the device chip. Saving or discarding returns to the deck's place
// when the edited profile is the active one on a connected deck.
// `leave` is the router's blocker for leaving the page with changes, `onDirty` reports them.
export default function ProfilesPage({ leave, onDirty } = {}) {
  const qc = useQueryClient();
  const t = useT();
  const toast = useToast();
  const { live: streamed } = useLive();
  const { data: deck, isError } = useDeck();
  const live = streamed ?? deck?.live;
  // 장치가 지금 보여 주는 화면(읽기 전용)과, 그 화면이 기기의 현재 위치(live.view)와 같은지.
  const { screen, syncing, failed: syncFailed, retry: retrySync } = useSyncedScreen(live);
  const device = deviceOf(live);
  const [editor, setEditor] = React.useState(following);
  const place = editorPlace(editor, device, deck?.profiles.active);
  const editId = place.profileId;
  const drafting = useProfileDraft(deck, editId);
  const { profile: serverProfile, server, token, draft, setDraft, errors, setErrors, dirty, view, missing, stale, begin, end, rebase } = drafting;
  const [renaming, setRenaming] = React.useState(false); // 편집 중인 프로필 탭을 그 자리에서 이름 입력칸으로
  const [nameDraft, setNameDraft] = React.useState("");
  const [saving, setSaving] = React.useState(false);
  const savingRef = React.useRef(false); // 같은 틱의 두 번째 클릭도 막는다
  const setNotice = (msg) => msg && toast(msg, "error"); // 오류는 토스트로 (성공 알림은 각 동작에서)
  const [dialog, setDialog] = React.useState(null);
  const [clash, setClash] = React.useState(null); // 저장 충돌: { latest, token, mine, theirs, both }
  const [replaced, setReplaced] = React.useState(null); // 같은 ID로 다시 만들어진 프로필에 저장하려 한 경우의 ID
  // 홈 화면 배치와 키·버튼·노브 지정은 서로 다른 일이라 한 번에 하나만 보여 준다 (초안은 함께 유지)
  const [tab, setTab] = React.useState(() => sessionStorage.getItem("opendeck.profileTab") || "home");
  const pickTab = (id) => { setTab(id); sessionStorage.setItem("opendeck.profileTab", id); };

  React.useEffect(() => { onDirty?.(dirty); }, [dirty]);
  // "Created again" belongs to the draft that hit it: once no changes are left, it is over.
  React.useEffect(() => { if (!dirty) setReplaced(null); }, [dirty]);
  const onLeave = React.useRef(null);
  React.useEffect(() => { if (leave?.status === "blocked") onLeave.current?.(); }, [leave?.status]);
  // The stored layout changed under a pinned place without local changes (a save, another
  // window, the file): find the place again, or its nearest parent, or home.
  const seen = React.useRef(null);
  const storedPages = server?.home_pages;
  React.useEffect(() => {
    const before = seen.current;
    seen.current = { id: editId, pages: storedPages };
    if (!before || before.id !== editId || before.pages === storedPages || !storedPages || dirty) return;
    setEditor((e) => relocate(e, before.pages, storedPages));
  }, [editId, storedPages, dirty]);
  // Invariant: a pinned home place always exists in the layout on screen. When it does not
  // (the folder went away while there were changes, or "use the latest" dropped them), go to
  // the nearest parent that exists, else home, and clear the selection.
  const shownPages = drafting.view?.pages || serverProfile?.home_pages;
  React.useEffect(() => {
    if (editor.follow || editor.feature != null || !shownPages) return;
    if (!locate(shownPages, editor.path, editor.page)) setEditor((e) => nearest(e, shownPages));
  }, [editor, shownPages]);
  // The edited profile is gone and nothing would be lost: follow the deck again.
  React.useEffect(() => {
    if (deck && !server && !dirty && !editor.follow) setEditor(following);
  }, [deck, server, dirty, editor.follow]);

  // D200X(extra_inputs === true)일 때만 버튼·노브를 말한다. 모델을 아직 모르면 키만.
  const extraInputs = deck?.model?.extra_inputs === true;
  const head = <PageHead title={t("profiles.title")} />;
  if (isError && !deck) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!deck || !serverProfile) return <>{head}<Skeleton /></>;
  const refresh = (state) => qc.setQueryData(DECK_KEY, state);
  const extra = deck.model.extra_inputs;
  const pages = view.pages || serverProfile.home_pages;
  const activeId = device.active ?? deck.profiles.active;
  const backToDeck = () => (editId === activeId && device.connected ? following : editor);

  // What the keys tab shows. Following: the deck's own place (deckView.js). Pinned: the
  // pinned place, with the deck's picture only while the deck is there.
  const there = !editor.follow && deckIsThere(place, device) && sameView(device.view, screen?.view) ? screen : null;
  const display = editor.follow
    ? displayContext({ active: true, live, screen, editHome: false, pages: serverProfile.home_pages, deckView: deck.live?.view })
    : place.feature != null ? { mode: "preview", screen: there }
    : !place.path.length && !place.page ? { mode: "home", screen: there }
    : (() => { const at = locate(pages, place.path, place.page); return at ? { mode: "location", screen: there, place: at } : { mode: "syncing", screen: null }; })();

  // Any interaction pins the place it starts on and the profile's base, before a change.
  const hold = (changes) => { begin(); if (changes || editor.follow) setEditor(pin(place, changes)); };
  const edit = (next) => { if (editor.follow) setEditor(pin(place)); setDraft(next); };
  const goTo = (target) => { end(); setEditor(target); };

  const blocked = blockedFolder(pages, view.assignments, view.global, extra);
  const save = async (after) => {
    if (blocked || savingRef.current) return false;
    savingRef.current = true;
    setSaving(true);
    const body = saveBody({ view, profile: serverProfile, profileId: editId, extra, newId, baseToken: token });
    const r = await api("PUT", "api/deck/assignments", body).catch(() => ({ ok: false, status: 0, body: { error: t("serverUnreachable") } }));
    savingRef.current = false;
    setSaving(false);
    const done = (state) => {
      refresh(state);
      end();
      setEditor(after ?? backToDeck());
      toast(t(editId !== activeId ? "profiles.savedInactive" : device.connected ? "profiles.saved" : "profiles.savedOffline"));
      return true;
    };
    if (r.ok) return done(r.body);
    if (r.status === 409 && CONFLICTS.includes(r.body.error)) {
      const latest = await api("GET", "api/deck").catch(() => null);
      if (latest?.ok) refresh(latest.body);
      const stored = latest?.body?.profiles.items.find((p) => p.id === editId);
      if (r.body.error === "profile_changed" && stored) {
        const c = conflict(serverProfile, stored, draft || {});
        // The first attempt landed (a lost answer) or the same edit was made elsewhere.
        if (c.landed) return done(latest.body);
        setClash({ ...c, latest: stored, token: latest.body.profiles.base_tokens?.[editId] });
        return false;
      }
      if (r.body.error === "profile_replaced") setReplaced(editId);
      toast(t(`conflict.${r.body.error}`), "error");
      return false;
    }
    setErrors(r.body.errors || { _: r.body.message || r.body.error });
    toast(t.error(r.body.message || r.body.error) || t("serverUnreachable"), "error");
    return false;
  };

  // 저장하면 기존 기능이 바뀌거나 가려지거나 지워질 때 한 번에 묻는다. 확인하면 저장, 취소하면 초안을 그대로 둔다.
  // 자리 바꾸기·옮기기처럼 기능이 남아 있는 변경과 빈 칸에 처음 지정하는 경우는 묻지 않는다.
  const changes = dirty ? draftChanges(view, serverProfile).map((c) => changeText(c, deck, t)) : [];
  const confirmSave = (after) => {
    if (!changes.length) return save(after);
    setDialog({
      title: t("change.title"),
      body: t("change.intro"),
      list: changes,
      buttons: [
        { label: t("dialog.save"), onClick: async () => { setDialog(null); await save(after); } },
        { label: t("dialog.cancel"), onClick: () => setDialog(null) },
      ],
    });
  };

  // Move the editor elsewhere (another profile, the deck's place). With changes, ask first:
  // save and go, discard and go, or keep editing. A blocked draft cannot be saved.
  const leaveTo = (target, then) => {
    setRenaming(false);
    if (!dirty) { goTo(target); then?.(); return; }
    setDialog({
      title: t("dialog.unsavedTitle"),
      body: blocked ? t.inputs("home.noExit", extraInputs, blocked) : t("dialog.unsavedBody", { name: serverProfile.name }),
      list: blocked ? undefined : changes,
      buttons: [
        { label: t("dialog.saveAndGo"), disabled: !!blocked, onClick: async () => { setDialog(null); if (await save(target)) then?.(); } },
        { label: t("dialog.discardAndGo"), onClick: () => { setDialog(null); goTo(target); then?.(); } },
        { label: t("dialog.keepEditing"), onClick: () => setDialog(null) },
      ],
    });
  };
  // 활성 프로필(연결됨)은 기기를 따라가고, 다른 프로필은 그 프로필의 홈을 고정해서 연다.
  const selectProfile = (id) => {
    if (id === editId) return;
    leaveTo(id === activeId && device.connected ? following : openProfile(id));
  };
  const discard = () => goTo(backToDeck());
  // The router asks before leaving the page with changes (the effect is above the early returns).
  onLeave.current = () => {
    if (!dirty) { leave.proceed(); return; }
    setDialog({
      title: t("dialog.unsavedTitle"),
      body: t("dialog.unsavedBody", { name: serverProfile.name }),
      list: blocked ? undefined : changes,
      buttons: [
        { label: t("dialog.saveAndGo"), disabled: !!blocked, onClick: async () => { setDialog(null); if (await save()) leave.proceed(); else leave.reset(); } },
        { label: t("dialog.discardAndGo"), onClick: () => { setDialog(null); end(); leave.proceed(); } },
        { label: t("dialog.keepEditing"), onClick: () => { setDialog(null); leave.reset(); } },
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
  // Keep a draft whose profile was deleted: a new profile with the same changes, to save there.
  const copyDraft = async () => {
    const r = await act("POST", "api/profiles", { name: undefined, source: "" }, (b) => t("profiles.created", { name: b.profile?.name ?? "" }));
    if (!r.ok) return;
    const created = r.body.profiles.items.find((p) => p.id === r.body.profile.id) || r.body.profile;
    const all = conflict(serverProfile, serverProfile, draft || {}).mine;
    setReplaced(null);
    setEditor(openProfile(created.id));
    rebase(created, r.body.profiles.base_tokens?.[created.id], reapply(serverProfile, created, draft || {}, all), created.id);
  };
  const create = (source) =>
    act("POST", "api/profiles", { name: undefined, source }, (b) => t("profiles.created", { name: b.profile?.name ?? "" }))
      .then((r) => r.ok && selectProfile(r.body.profile.id));
  const startRename = () => { setNameDraft((server ?? serverProfile).name); setRenaming(true); };
  const commitRename = async () => {
    const name = nameDraft.trim();
    if (!name) { toast(t("profiles.nameEmpty"), "error"); return; }
    if (name === (server ?? serverProfile).name) { setRenaming(false); return; }
    const r = await act("POST", `api/profiles/${editId}/rename`, { name }, t("profiles.renamed", { name }));
    if (r.ok) setRenaming(false);
  };
  const remove = async (id) => {
    const plan = (await api("GET", `api/profiles/${id}/delete-plan`)).body;
    const lines = [];
    // "A/knob:1:press" = 다른 프로필(A)의 칸. 내부 표기 대신 프로필 이름과 사람이 읽는 칸 이름으로 보여 준다.
    // 물리 버튼·노브는 D200X(extra_inputs)일 때만 서버가 나열한다. 여기서도 한 번 더 거른다.
    const slotLabel = (k) => {
      const [pid, slot] = k.includes("/") ? k.split("/") : [null, k];
      if (!pid) return slotName(slot, t);
      const owner = deck.profiles.items.find((p) => p.id === pid)?.name ?? pid;
      return t("dialog.slotInProfile", { profile: owner, slot: slotName(slot, t) });
    };
    const assigned = (plan.assigned || []).filter((k) => deck.model.extra_inputs || !/(^|\/)(knob|phys):/.test(k));
    if (assigned.length) lines.push(t("dialog.assigned", { slots: assigned.map(slotLabel).join(", ") }));
    if (plan.trash_full) lines.push(t("dialog.trashFull", { name: plan.oldest }));
    const doDelete = async () => {
      setDialog(null);
      const gone = deck.profiles.items.find((p) => p.id === id)?.name ?? id;
      const r = await act("DELETE", `api/profiles/${id}${plan.trash_full ? "?confirm_trash_full=1" : ""}`, undefined, t("profiles.deleted", { name: gone }));
      if (r.ok && id === editId) goTo(following);
    };
    setDialog({
      title: t("dialog.deleteTitle", { name: deck.profiles.items.find((p) => p.id === id)?.name }),
      body: lines.length ? lines.join(" ") : t("dialog.toTrash"),
      danger: true,
      buttons: [{ label: t("dialog.delete"), onClick: doDelete }, { label: t("dialog.cancel"), onClick: () => setDialog(null) }],
    });
  };
  const atLimit = deck.profiles.items.length >= deck.profiles.max_active;

  return (
    <>
      <PageHead title={t("profiles.title")}>
        <div className="page-meta">
          <span className="chip"><Icon name="cpu" />{deck.model.model}<span className="muted">{t.option("model_source", deck.model.source)}</span></span>
          {device.connected && !syncing && screen?.page_name && <span className="chip"><Icon name="hash" />{t("deck.pageChip", { name: screen.page_name })}</span>}
          {live && (
            <span className={`chip${live.connected ? " is-on" : ""}`}>
              <span className={`lamp${live.connected ? " is-on" : ""}`} aria-hidden="true" />
              {t(live.connected ? "profiles.connected" : "profiles.disconnected")}
            </span>
          )}
        </div>
      </PageHead>
      <ModelHint model={deck.model.model} source={deck.model.source} />
      <div className="edit-where" role="status">
        <span>{t(editor.follow ? "profiles.followingDeck" : "profiles.editingPinned", { name: serverProfile.name })}</span>
        {!editor.follow && device.connected && (
          <button type="button" className="btn btn-sm" onClick={() => leaveTo(following)}>
            <Icon name="activity" />{t("profiles.toDeck")}
          </button>
        )}
      </div>
      {(missing || replaced === editId) && (
        <div className="notice draft-missing" role="alert">
          <Icon name="alert" />
          <span>{t(`conflict.missing_${missing || "replaced"}`, { name: serverProfile.name })}</span>
          {missing === "trashed" && <button type="button" className="btn btn-sm" onClick={() => act("POST", `api/profiles/${editId}/restore`, undefined, t("profiles.restored"))}>{t("conflict.restore")}</button>}
          <button type="button" className="btn btn-sm" onClick={copyDraft}>{t("conflict.copy")}</button>
          <button type="button" className="btn btn-sm btn-quiet" onClick={() => { setReplaced(null); goTo(following); }}>{t("dialog.discard")}</button>
        </div>
      )}
      {stale && !missing && <p className="notice draft-stale" role="status"><Icon name="alert" />{t("conflict.stale")}</p>}

      <ProfileToolbar deck={deck} editId={editId} activeId={activeId} atLimit={atLimit}
                      renaming={renaming} nameDraft={nameDraft} onNameDraft={setNameDraft}
                      onSelect={selectProfile} onStartRename={startRename} onCommitRename={commitRename}
                      onCancelRename={() => setRenaming(false)} onCreate={create} onRemove={remove}
                      onActivate={() => act("POST", "api/profiles/switch", { id: editId }, t("profiles.activated", { name: serverProfile.name }))}
                      onRestore={(p) => {
                        if (atLimit) return setNotice(t("profiles.restoreLimit"));
                        return act("POST", `api/profiles/${p.id}/restore`, undefined, t("profiles.restored"));
                      }}
                      onPurge={(p) => act("DELETE", `api/trash/${p.id}`, undefined, t("profiles.purged"))} />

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
            <Icon name={icon} />{id === "inputs" ? t.inputs(label, extraInputs) : t(label)}
          </button>
        ))}
      </div>
      <p className="view-desc">{tab === "home" ? t("profiles.tabHomeDesc") : t.inputs("profiles.tabInputsDesc", extraInputs)}</p>

      <div role="tabpanel" id="panel-home" aria-labelledby="tab-home" hidden={tab !== "home"}>
      <FolderEditor key={editId} pages={pages} assignments={view.assignments} extraInputs={extraInputs}
                    place={{ path: place.path, page: place.page, slot: slotIndex(place.selected) }}
                    waiting={editor.follow && display.mode === "syncing"}
                    onPlace={(next) => { begin(); setEditor(openPlace(place, next.path, next.page, `btn:${next.slot}`)); }}
                    onBegin={() => hold()}
                    assignmentLabel={i => actionName(view.assignments[`btn:${i}`], deck, t)}
                    onEditKey={i => { hold({ selected: `btn:${i}` }); pickTab("inputs"); }}
                    saved={serverProfile.folder_trash || []} trash={view.trash ?? serverProfile.folder_trash ?? []}
                    emptied={view.emptied || []} onTrash={change => edit({ ...view, ...change })}
                    quickPages={view.quickPages}
                    onChange={(pages, created) => edit({
                      ...view, pages,
                      quickPages: created ? [...(view.quickPages || []), created] : view.quickPages,
                    })} />
      </div>
      <div role="tabpanel" id="panel-inputs" aria-labelledby="tab-inputs" hidden={tab !== "inputs"} className="editor">
        <DeckInputsTab key={`${editId}-${display.mode}`} deck={deck} profile={serverProfile} draft={draft} view={view}
                       mode={display.mode} screen={display.screen} place={display.place}
                       pinned={!editor.follow} deckAway={!editor.follow && !deckIsThere(place, device)}
                       onEditHome={(on) => (on ? hold({ path: [], page: 0, feature: null, viewId: null, selected: null }) : leaveTo(following))}
                       onEditPlace={(at, slot) => { hold({ path: at.path, page: at.page, feature: null, viewId: null, selected: `btn:${slot}` }); pickTab("home"); }}
                       syncFailed={syncFailed} onRetry={retrySync} selected={place.selected ?? "btn:0"} onSelect={(slot) => hold({ selected: slot })}
                       onBegin={() => hold()} onDraft={edit} onNotice={setNotice} />
      </div>

      <div className={`action-bar${dirty ? " is-dirty" : ""}`}>
        <span className="action-status">
          {blocked && <span role="alert" className="error-text">{t.inputs("home.noExit", extraInputs, blocked)}</span>}
          {/* 바뀐 것이 없으면 막대 자체가 숨겨져 있으므로 안내 문구를 두지 않는다. */}
          {dirty && <><span className="dirty-dot" aria-hidden="true" />{t("profiles.dirty")}</>}
          {Object.keys(errors).length > 0 && (
            <span className="errors" role="alert">
              {Object.entries(errors).map(([k, v]) => <span key={k} className="error-text"><Icon name="alert" />{k === "_" ? t.error(v) : `${slotName(k, t)}: ${t.error(v)}`}</span>)}
            </span>
          )}
        </span>
        <span className="action-buttons">
          <button type="button" className="btn" disabled={!dirty || saving} onClick={discard}>{t("profiles.discard")}</button>
          <button type="button" className="btn btn-primary" disabled={!dirty || saving || !!blocked} onClick={() => confirmSave()}><Icon name="check" />{t("profiles.saveApply")}</button>
        </span>
      </div>

      {clash && <ConflictDialog clash={clash} deck={deck}
        onReapply={(chosen) => { rebase(clash.latest, clash.token, reapply(serverProfile, clash.latest, draft || {}, chosen)); setClash(null); toast(t("conflict.reapplied")); }}
        onLatest={() => { setClash(null); goTo(editor); }}
        onKeep={() => setClash(null)} />}
      {dialog && <ConfirmDialog title={dialog.title} buttons={dialog.buttons} danger={dialog.danger}>
        <p>{dialog.body}</p>
        {dialog.list?.length > 0 && <ul className="change-list">{dialog.list.map((line, i) => <li key={i}>{line}</li>)}</ul>}
      </ConfirmDialog>}
    </>
  );
}
