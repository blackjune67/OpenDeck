import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { blockedFolder } from "../../domain/navigation.js";
import { displayContext, saveBody } from "../../domain/profileDraft.js";
import { placeInDraft } from "../../domain/deckView.js";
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
import { actionName, slotName } from "../../shared/deck/slotLabels.js";
import { useProfileDraft } from "./useProfileDraft.js";
import DeckInputsTab from "./deck-inputs/DeckInputsTab.jsx";
import FolderEditor from "./home-editor/FolderEditor.jsx";

import { newId } from "../../shared/id/newId.js";

const api = sendJson;

// The profile screen: picks the profile to edit, owns the draft both tabs share
// (through useProfileDraft) and runs the profile commands. Dialogs, toasts, the
// remembered tab and selection are screen state and stay here.
export default function ProfilesPage() {
  const qc = useQueryClient();
  const t = useT();
  const toast = useToast();
  const { live } = useLive();
  const { data: deck, isError } = useDeck();
  // 장치가 지금 보여 주는 화면(읽기 전용)과, 그 화면이 기기의 현재 위치(live.view)와 같은지.
  // live.jsx 가 장치 상태가 바뀔 때마다 다시 읽게 하고, 어긋나면 몇 번 더 읽는다.
  const { screen, syncing, failed: syncFailed, retry: retrySync } = useSyncedScreen(live ?? deck?.live);
  const { editId, setEditId, profile: serverProfile, draft, setDraft, errors, setErrors, dirty, view, discard } = useProfileDraft(deck);
  const [renaming, setRenaming] = React.useState(false); // 편집 중인 프로필 탭을 그 자리에서 이름 입력칸으로
  const [nameDraft, setNameDraft] = React.useState("");
  const [saving, setSaving] = React.useState(false);
  const setNotice = (msg) => msg && toast(msg, "error"); // 오류는 토스트로 (성공 알림은 각 동작에서)
  const [dialog, setDialog] = React.useState(null);
  const [selected, setSelected] = React.useState("btn:0"); // 화면에서 고른 입력 (표시용)
  // 홈 화면 배치와 키·버튼·노브 지정은 서로 다른 일이라 한 번에 하나만 보여 준다 (초안은 함께 유지)
  const [tab, setTab] = React.useState(() => sessionStorage.getItem("opendeck.profileTab") || "home");
  const pickTab = (id) => { setTab(id); sessionStorage.setItem("opendeck.profileTab", id); };

  const [editHome, setEditHome] = React.useState(false);
  // 홈 편집기를 기기의 폴더·페이지에서 열 때의 목적지 { path, page, slot, seq }
  const [focus, setFocus] = React.useState(null);
  const activeId = live?.active_profile ?? deck?.profiles.active;
  const display = displayContext({
    active: editId === activeId, live: live ?? deck?.live, screen, editHome,
    pages: serverProfile?.home_pages, deckView: deck?.live?.view,
  });
  React.useEffect(() => {
    if (display.mode === "home") setEditHome(false);
  }, [display.mode]);

  // D200X(extra_inputs === true)일 때만 버튼·노브를 말한다. 모델을 아직 모르면 키만.
  const extraInputs = deck?.model?.extra_inputs === true;
  const head = <PageHead title={t("profiles.title")} />;
  if (isError && !deck) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!deck || !serverProfile) return <>{head}<Skeleton /></>;
  const refresh = (state) => qc.setQueryData(DECK_KEY, state);
  const extra = deck.model.extra_inputs;
  const pages = view.pages || serverProfile.home_pages;

  const blocked = blockedFolder(view.pages || serverProfile.home_pages, view.assignments, view.global, extra);
  const save = async () => {
    if (blocked) return false;
    setSaving(true);
    const r = await api("PUT", "api/deck/assignments", saveBody({ view, profile: serverProfile, profileId: editId, extra, newId })).catch(() => ({ ok: false, body: { error: t("serverUnreachable") } }));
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

  // 저장하면 기존 기능이 바뀌거나 가려지거나 지워질 때 한 번에 묻는다. 확인하면 저장, 취소하면 초안을 그대로 둔다.
  // 자리 바꾸기·옮기기처럼 기능이 남아 있는 변경과 빈 칸에 처음 지정하는 경우는 묻지 않는다.
  const changes = dirty ? draftChanges(view, serverProfile).map((c) => changeText(c, deck, t)) : [];
  const confirmSave = () => {
    if (!changes.length) return save();
    setDialog({
      title: t("change.title"),
      body: t("change.intro"),
      list: changes,
      buttons: [
        { label: t("dialog.save"), onClick: async () => { setDialog(null); await save(); } },
        { label: t("dialog.cancel"), onClick: () => setDialog(null) },
      ],
    });
  };

  const selectProfile = (id) => {
    if (id === editId) return;
    setRenaming(false);
    if (!dirty) { setEditId(id); setDraft(null); setErrors({}); return; }
    setDialog({
      title: t("dialog.unsavedTitle"),
      body: blocked ? t.inputs("home.noExit", extraInputs, blocked) : t("dialog.unsavedBody", { name: serverProfile.name }),
      list: blocked ? undefined : changes,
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

  return (
    <>
      <PageHead title={t("profiles.title")}>
        <div className="page-meta">
          <span className="chip"><Icon name="cpu" />{deck.model.model}<span className="muted">{t.option("model_source", deck.model.source)}</span></span>
          {live && !syncing && screen?.page_name && <span className="chip"><Icon name="hash" />{t("deck.pageChip", { name: screen.page_name })}</span>}
          {live && (
            <span className={`chip${live.connected ? " is-on" : ""}`}>
              <span className={`lamp${live.connected ? " is-on" : ""}`} aria-hidden="true" />
              {t(live.connected ? "profiles.connected" : "profiles.disconnected")}
            </span>
          )}
        </div>
      </PageHead>
      <ModelHint model={deck.model.model} source={deck.model.source} />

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
      <FolderEditor key={editId} pages={pages} focus={focus?.profileId === editId ? focus : null} onFocused={() => setFocus(null)} assignments={view.assignments} extraInputs={extraInputs}
                    assignmentLabel={i => actionName(view.assignments[`btn:${i}`], deck, t)}
                    onEditKey={i => { setEditHome(display.mode !== "home"); setSelected(`btn:${i}`); pickTab("inputs"); }}
                    saved={serverProfile.folder_trash || []} trash={view.trash ?? serverProfile.folder_trash ?? []}
                    emptied={view.emptied || []} onTrash={change => setDraft({ ...view, ...change })}
                    quickPages={view.quickPages}
                    onChange={(pages, created) => setDraft({
                      ...view, pages,
                      quickPages: created ? [...(view.quickPages || []), created] : view.quickPages,
                    })} />
      </div>
      <div role="tabpanel" id="panel-inputs" aria-labelledby="tab-inputs" hidden={tab !== "inputs"} className="editor">
        <DeckInputsTab key={`${editId}-${display.mode}`} deck={deck} profile={serverProfile} draft={draft} view={view}
                       mode={display.mode} screen={display.screen} place={display.place} onEditHome={setEditHome}
                       onEditPlace={(place, slot) => {
                         // 기기 좌표는 저장된 배치 기준이다. 초안에서 폴더를 옮겼으면 같은 폴더를 찾아 연다.
                         const target = placeInDraft(serverProfile.home_pages, pages, place.path, place.page);
                         if (!target) return setNotice(t("profiles.placeMissing"));
                         setFocus({ profileId: editId, ...target, slot, seq: Date.now() });
                         pickTab("home");
                       }}
                       syncFailed={syncFailed} onRetry={retrySync} selected={selected} onSelect={setSelected}
                       onDraft={setDraft} onNotice={setNotice} />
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
          <button type="button" className="btn btn-primary" disabled={!dirty || saving || !!blocked} onClick={confirmSave}><Icon name="check" />{t("profiles.saveApply")}</button>
        </span>
      </div>

      {dialog && <ConfirmDialog title={dialog.title} buttons={dialog.buttons} danger={dialog.danger}>
        <p>{dialog.body}</p>
        {dialog.list?.length > 0 && <ul className="change-list">{dialog.list.map((line, i) => <li key={i}>{line}</li>)}</ul>}
      </ConfirmDialog>}
    </>
  );
}
