// Where a list opened from a field goes, from the field's box alone: the list starts 4px under
// the field, from its left edge. It shifts to end at the field's right edge, then to stay 8px
// inside the window. It shrinks before it flips, and opens above only when below cannot show
// `minHeight` (one row, plus a search box and tabs where there are some) and above has more room.
//   anchor   the field's DOMRect-like box: left, top, right, bottom, width
//   viewport { width, height }
//   width    "anchor" to match the field, or a preferred width that never goes under the field's
//   height   the list's natural height
export const GAP = 4;
export const MARGIN = 8;

export function placeList(anchor, viewport, { width = "anchor", height, minHeight = 44 } = {}) {
  const room = Math.max(0, viewport.width - 2 * MARGIN);
  const w = Math.min(width === "anchor" ? anchor.width : Math.max(width, anchor.width), room);
  let left = anchor.left;
  if (left + w > viewport.width - MARGIN) left = anchor.right - w;
  left = Math.min(Math.max(left, MARGIN), viewport.width - MARGIN - w);

  const below = Math.max(0, viewport.height - MARGIN - (anchor.bottom + GAP));
  const above = Math.max(0, anchor.top - GAP - MARGIN);
  const need = Math.min(height, minHeight);
  const up = below < need && above > below;
  const maxHeight = up ? above : below;
  const shown = Math.min(height, maxHeight);
  const top = up ? anchor.top - GAP - shown : anchor.bottom + GAP;
  return { left, top, width: w, maxHeight, side: up ? "top" : "bottom" };
}
