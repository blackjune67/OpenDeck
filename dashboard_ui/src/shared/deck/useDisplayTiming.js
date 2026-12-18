import React from "react";

// Opt in locally with /?trace=1#/profiles. Never send measurements to the deck.
export function useDisplayTiming(screen) {
  const root = React.useRef(null);
  const id = screen?.view?.view_id;
  const rev = screen?.rev;
  React.useEffect(() => {
    const node = root.current;
    if (!node || !id || new URLSearchParams(window.location.search).get("trace") !== "1") return;
    let cancelled = false;
    let raf;
    const images = Array.from(node.querySelectorAll("img"));
    Promise.allSettled(images.map((img) => img.decode())).then((results) => {
      if (cancelled) return;
      raf = requestAnimationFrame(() => {
        if (!node.isConnected || document.hidden) return;
        const failed = results.filter((r) => r.status === "rejected").length;
        const time = Math.round(performance.timeOrigin + performance.now());
        console.debug(`deck-display view=${id} rev=${rev} t6_unix_ms=${time} failed=${failed}`);
      });
    });
    return () => {
      cancelled = true;
      if (raf !== undefined) cancelAnimationFrame(raf);
    };
  }, [id, rev]);
  return root;
}
