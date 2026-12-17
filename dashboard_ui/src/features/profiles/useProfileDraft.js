import React from "react";
import { isDirty, viewOf } from "../../domain/profileDraft.js";

// The profile being edited (editId) and the draft both tabs share. editId is not the
// device's active profile: it is picked once, and only moves when its profile is gone.
// A server refetch only replaces deck; the draft is reset by the transitions here and by
// the page's save, discard and switch commands.
export function useProfileDraft(deck) {
  const [editId, setEditId] = React.useState(null);
  const [draft, setDraft] = React.useState(null); // 저장 전 초안: Save 전에는 장치에 적용되지 않는다
  const [errors, setErrors] = React.useState({});
  const profile = deck && deck.profiles.items.find((p) => p.id === editId);

  // 처음 열 때 한 번만 활성 프로필을 편집 대상으로 고른다 (이후 장치가 전환해도 따라가지 않는다)
  React.useEffect(() => {
    if (deck && editId === null) setEditId(deck.profiles.active);
  }, [deck, editId]);
  React.useEffect(() => {
    if (deck && editId !== null && !profile) {  // 편집 중인 프로필이 삭제된 경우에만 이동
      setEditId(deck.profiles.items[0].id);
      setDraft(null);
    }
  }, [deck, editId, profile]);

  const dirty = !!deck && isDirty(draft, profile);
  React.useEffect(() => {
    if (!dirty) return;
    const h = (e) => { e.preventDefault(); e.returnValue = ""; };
    window.addEventListener("beforeunload", h);
    return () => window.removeEventListener("beforeunload", h);
  }, [dirty]);

  return {
    editId, setEditId, profile, draft, setDraft, errors, setErrors, dirty,
    view: profile ? viewOf(draft, profile) : null,
    discard: () => { setDraft(null); setErrors({}); },
  };
}
