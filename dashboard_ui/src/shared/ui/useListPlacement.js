import React from "react";
import { placeList } from "./listPlacement.js";

// Keeps an open list under the field that opened it, in the top layer so no card, folded
// section, sticky panel or dialog clips it. Only while open: it places the list again when the
// window or any scrolling box moves, and calls `onLost` when the field goes away, is hidden or
// is disabled, so a list never stays behind or applies to another field.
//   anchor, panel   refs to the field and the list
//   options         passed to placeList (width, minHeight)
export function useListPlacement(open, anchor, panel, options, onLost) {
  const latest = React.useRef();
  latest.current = { options, onLost };
  React.useLayoutEffect(() => {
    const list = panel.current;
    const field = anchor.current;
    if (!open || !list || !field || typeof window === "undefined") return;
    if (!list.matches?.(":popover-open")) list.showPopover?.();
    const place = () => {
      const box = field.getBoundingClientRect();
      if (!field.isConnected || field.disabled || (box.width === 0 && box.height === 0)) {
        latest.current.onLost();
        return;
      }
      list.style.maxHeight = "";
      const height = list.getBoundingClientRect().height;
      const at = placeList(box, { width: window.innerWidth, height: window.innerHeight },
        { ...latest.current.options, height });
      list.style.left = `${at.left}px`;
      list.style.top = `${at.top}px`;
      list.style.width = `${at.width}px`;
      list.style.maxHeight = `${at.maxHeight}px`;
      list.dataset.side = at.side;
    };
    place();
    // Scrolling the list itself does not move it.
    const moved = (e) => { if (!list.contains(e.target)) place(); };
    window.addEventListener("resize", place);
    window.addEventListener("scroll", moved, true);
    const watch = typeof ResizeObserver === "function" ? new ResizeObserver(place) : null;
    watch?.observe(field);
    // App results can replace a short loading row while the list opens upwards.
    watch?.observe(list);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", moved, true);
      watch?.disconnect();
      if (list.matches?.(":popover-open")) list.hidePopover?.();
    };
  }, [open]);
}
