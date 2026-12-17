import React from "react";
import { isDirty, viewOf } from "../../domain/profileDraft.js";

// ProfileDraft: the edit session of one profile, kept apart from the deck's place (live
// state) and the edit place (EditorView in ProfilesPage).
// session = { profileId, origin, token, draft }: the profile as it was when editing began,
// its save base (base_tokens from the deck read), and the unsaved draft (null until the
// first change). A refetch never replaces origin or token while there are changes, so a
// save is checked against what the user started from; without changes the session follows
// the stored profile. A deleted profile keeps its draft until the user decides.
export function useProfileDraft(deck, profileId) {
  const [session, setSession] = React.useState(null);
  const [errors, setErrors] = React.useState({});
  const server = (deck && deck.profiles.items.find((p) => p.id === profileId)) || null;
  const serverToken = deck?.profiles.base_tokens?.[profileId] ?? null;
  const mine = session?.profileId === profileId ? session : null;
  const origin = mine?.origin ?? server;
  const draft = mine?.draft ?? null;
  const dirty = !!origin && isDirty(draft, origin);

  // Without changes, a newer stored profile (another window, the file, a restore) replaces the base.
  React.useEffect(() => {
    if (mine && !dirty && server && serverToken !== mine.token) {
      // Only the session seen in this render: a change queued since then is kept.
      setSession((s) => (s === mine ? { profileId, origin: server, token: serverToken, draft: null } : s));
    }
  }, [mine, dirty, server, serverToken, profileId]);

  React.useEffect(() => {
    if (!dirty) return;
    const h = (e) => { e.preventDefault(); e.returnValue = ""; };
    window.addEventListener("beforeunload", h);
    return () => window.removeEventListener("beforeunload", h);
  }, [dirty]);

  const fresh = () => ({ profileId, origin: server, token: serverToken, draft: null });
  const missing = !server && mine
    ? (deck?.profiles.trash.some((p) => p.id === profileId) ? "trashed" : "deleted")
    : null;
  return {
    profile: origin,
    server,
    token: mine ? mine.token : serverToken,
    draft, errors, setErrors, dirty, missing,
    // Changed elsewhere after this draft began; a save will be refused and compared.
    stale: dirty && !!server && serverToken !== mine?.token,
    view: origin ? viewOf(draft, origin) : null,
    // Pin the base when an interaction starts, before any change. Functional, so a change
    // made earlier in the same event (setDraft, then a move that begins) is kept.
    begin: () => { if (server) setSession((s) => (s?.profileId === profileId ? s : fresh())); },
    setDraft: (next) => setSession((s) => ({ ...(s?.profileId === profileId ? s : fresh()), draft: next })),
    // Start over from a newer stored profile (a save conflict), with a draft on top of it.
    // `id` moves the draft to another profile (a copy of a deleted one).
    rebase: (latest, token, next, id = profileId) => setSession({ profileId: id, origin: latest, token, draft: next }),
    end: () => { setSession(null); setErrors({}); },
  };
}
