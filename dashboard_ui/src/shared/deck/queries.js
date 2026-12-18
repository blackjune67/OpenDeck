import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { readJson } from "../api/client.js";
import { sameView } from "../../domain/deckView.js";

// Server state shared by the status and profile screens.
export const DECK_KEY = ["deck"];
export const SCREEN_KEY = ["deck-screen"];

export const useDeck = () => useQuery({ queryKey: DECK_KEY, queryFn: () => readJson("api/deck") });

// live.jsx invalidates this when the device has finished writing a new screen.
export const useDeckScreen = () =>
  useQuery({ queryKey: SCREEN_KEY, queryFn: () => readJson("api/deck/screen") });

const RETRIES = 4;

// The completed screen, and whether it belongs to the live place (`live.view`).
// While they differ the deck and profile reads are tried again a few times; after that
// `failed` is set and `retry` starts over. Clock frames never change the place, so a
// ticking clock adds no requests.
export function useSyncedScreen(live) {
  const qc = useQueryClient();
  const { data: screen } = useDeckScreen();
  const { data: deck, isFetching: readingLayout } = useDeck();
  const target = live?.connected !== false ? live?.view : null;
  const pictureReady = sameView(target, screen?.view);
  const matched = pictureReady && sameView(target, deck?.live?.view);
  const [tries, setTries] = React.useState(0);
  const id = target?.view_id;
  React.useEffect(() => setTries(0), [id]);
  // A slow USB transfer can outlast all retries. A screen event then only
  // refreshes the picture. Recover its layout once, without polling or
  // interrupting a request that's still in flight.
  const recovered = React.useRef(null);
  React.useEffect(() => {
    if (!pictureReady || matched || readingLayout || tries < RETRIES || recovered.current === id) return;
    recovered.current = id;
    qc.invalidateQueries({ queryKey: DECK_KEY });
  }, [id, pictureReady, matched, readingLayout, tries, qc]);
  const refetch = React.useCallback(() => {
    qc.invalidateQueries({ queryKey: SCREEN_KEY });
    qc.invalidateQueries({ queryKey: DECK_KEY });
  }, [qc]);
  React.useEffect(() => {
    if (!id || matched || tries >= RETRIES) return;
    const timer = setTimeout(() => { refetch(); setTries((n) => n + 1); }, 400 * (tries + 1));
    return () => clearTimeout(timer);
  }, [id, matched, tries, refetch]);
  return {
    screen,
    syncing: !!id && !matched,
    failed: !!id && !matched && tries >= RETRIES,
    retry: () => { setTries(0); refetch(); },
  };
}
