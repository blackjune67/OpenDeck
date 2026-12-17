// Deck slot vocabulary shared by the profile screen. No React, no translations:
// screens turn these values into words.

export const NONE = "none";
export const KNOB_PARTS = ["left", "press", "right"];
export const IDENTITY = Array.from({ length: 14 }, (_, i) => i);
export const WIDE_KEY = 13; // 마지막 줄 오른쪽 두 칸은 하나의 넓은 화면(작은 창)
export const isSet = (v) => !!v && v !== "none";

// "page:3" -> ["page", "3"]
export const split = (v) => {
  const i = (v || NONE).indexOf(":");
  return i < 0 ? [v || NONE, ""] : [v.slice(0, i), v.slice(i + 1)];
};

// ---- 노브 회전: 기능 하나 = 왼쪽(내림) + 오른쪽(올림) 한 쌍 ----
// 저장되는 데이터는 그대로 knob:k:left / knob:k:right (예: volume_down / volume_up). 화면에서만 쌍으로 묶는다.
const PAIR_SUFFIXES = [["_down", "_up"], ["_previous", "_next"], ["_prev", "_next"]]; // [내림(왼쪽), 올림(오른쪽)]

// deck.actions 에서 회전에 쓸 수 있는 기능을 찾는다: 방향 기능 중 이름이 쌍을 이루는 것, 짝이 없는 것은 단독으로
export function rotationFunctions(deck) {
  const dir = deck.actions.filter((a) => a.directional && !a.prefix && a.id !== NONE).map((a) => a.id);
  const ids = new Set(dir);
  const used = new Set();
  const out = [];
  for (const id of dir) {
    for (const [lo, hi] of PAIR_SUFFIXES) {
      if (!id.endsWith(hi)) continue;
      const base = id.slice(0, -hi.length);
      const down = base + lo;
      if (ids.has(down) && !used.has(down) && !used.has(id)) {
        out.push({ id: base, left: down, right: id });
        used.add(down).add(id);
        break;
      }
    }
  }
  for (const id of dir) if (!used.has(id)) out.push({ id, left: id, right: id, single: true }); // 짝 없음: 양쪽 같은 기능
  return out;
}

// 지금 저장된 왼쪽/오른쪽 지정이 어떤 회전 기능인지: 기능 | "none" | "custom"
export function currentRotation(k, view, fns) {
  const left = view.global[`knob:${k}:left`] || NONE;
  const right = view.global[`knob:${k}:right`] || NONE;
  if (left === NONE && right === NONE) return { kind: "none", left, right };
  const fn = fns.find((f) => f.left === left && f.right === right);
  return fn ? { kind: "fn", fn, left, right } : { kind: "custom", left, right };
}
