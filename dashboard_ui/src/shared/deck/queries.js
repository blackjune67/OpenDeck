import { useQuery } from "@tanstack/react-query";
import { readJson } from "../api/client.js";

// Server state shared by the status and profile screens.
export const DECK_KEY = ["deck"];
export const SCREEN_KEY = ["deck-screen"];

export const useDeck = () => useQuery({ queryKey: DECK_KEY, queryFn: () => readJson("api/deck") });

// live.jsx invalidates this when the device has finished writing a new screen.
export const useDeckScreen = () =>
  useQuery({ queryKey: SCREEN_KEY, queryFn: () => readJson("api/deck/screen") });
