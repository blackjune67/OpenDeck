import { useEffect } from "react";

// Only the installed macOS window supplies this bridge. The HTTP API
// never accepts update commands or owns Sparkle's preferences.
export function updateBridge() {
  return globalThis.webkit?.messageHandlers?.openDeckUpdates;
}

export function useNativeDraft(dirty) {
  useEffect(() => {
    const bridge = updateBridge();
    if (!bridge) return;
    const report = (value) => bridge.postMessage({ action: "draft", value }).catch(() => {});
    report(!!dirty);
    return () => { if (dirty) report(false); };
  }, [dirty]);
}
