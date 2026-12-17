import { useQuery } from "@tanstack/react-query";
import { readJson } from "../api/client.js";

// Server state shared by the status and profile screens. Keys and polling intervals
// are part of the contract: live.jsx invalidates the same keys on device events.
export const DECK_KEY = ["deck"];
export const SCREEN_KEY = ["deck-screen"];

export const useDeck = () => useQuery({ queryKey: DECK_KEY, queryFn: () => readJson("api/deck") });

// The device's current page, read-only. Polling catches drawing that finishes a little after a page change.
export const useDeckScreen = () =>
  useQuery({ queryKey: SCREEN_KEY, queryFn: () => readJson("api/deck/screen"), refetchInterval: 3000 });
