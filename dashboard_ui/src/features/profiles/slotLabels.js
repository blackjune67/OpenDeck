import { NONE, WIDE_KEY, KNOB_PARTS, split } from "../../domain/deckSlots.js";

// 사람이 읽는 슬롯 이름: "knob:0:left" -> "Knob 1 · turn left"
export function slotName(slot, t) {
  const [kind, a, b] = slot.split(":");
  const n = Number(a) + 1;
  if (kind === "btn") return t(Number(a) === WIDE_KEY ? "slot.keyWide" : "slot.key", { n });
  if (kind === "phys") return t("slot.button", { n });
  if (kind === "knob") return t("slot.knobPart", { n, part: [...KNOB_PARTS, "rotate"].includes(b) ? t(`part.${b}`) : b });
  return slot;
}

// 지정된 기능의 짧은 이름 (없음이면 null)
export function actionName(value, deck, t) {
  if (value?.type === "app") return value.name;
  if (!value || value === NONE) return null;
  const [base, arg] = split(value);
  if (base === "profile") return t("action.profileChip", { name: deck.profiles.items.find((p) => p.id === arg)?.name ?? arg });
  const spec = deck.actions.find((a) => a.id === base);
  if (!spec) return value;
  const label = t.action(spec.id, spec.label);
  return spec.prefix ? t.actionWithArg(spec.id, label, arg) : label;
}

// 장치가 지금 그린 원래 버튼의 한 줄 글자 (기기 언어 그대로, 그림만 있는 칸은 null)
export function screenLabel(screen, slot) {
  const k = screen?.keys?.find((x) => x.slot === slot);
  if (!k) return null;
  const text = [k.header, k.title].filter(Boolean).join(" ").trim() || k.sub;
  return text || null;
}
