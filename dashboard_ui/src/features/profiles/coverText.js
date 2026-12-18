// Sentences for what a save takes away, shared by the keys tab's inspector and the save
// confirmation. Wording matches the home tab's "hidden under this key" note.
import { tapOf } from "../../domain/pressActions.js";
import { isFolder } from "../../domain/folderTransfer.js";
import { isLayoutAction } from "../../domain/deviceEditor.js";
import { actionName, slotName } from "../../shared/deck/slotLabels.js";

export function coverText({ i, item }, t) {
  item = tapOf(item);
  const n = i + 1;
  if (isFolder(item)) return t("cover.folder", { n, name: item.name });
  if (item?.type === "app") return t("cover.app", { n, name: item.name });
  return t("cover.item", { n, name: t("home." + item) });
}

// A layout slot: empty, a folder, an app, a home item or (format 2) a device action.
const homeName = (item, deck, t) =>
  !item ? t("home.empty")
    : isFolder(item) ? t("change.folder", { name: item.name })
    : item.type === "app" ? item.name
    : isLayoutAction(item) ? actionName(item, deck, t) ?? item
    : t("home." + item);

// Keys: "" is the page default and "none" turns the key off. Buttons and knobs: both mean not assigned.
const assignName = (slot, v, deck, t) =>
  !v || v === "none"
    ? t(!slot.startsWith("btn:") ? "profiles.none" : v ? "action.keyOff" : "profiles.pageDefault")
    : actionName(v, deck, t) ?? String(v);

const place = ({ folders, page, slot }, t) =>
  folders.length
    ? t("change.inFolder", { name: folders.at(-1), page: page + 1, n: slot + 1 })
    : t("change.home", { page: page + 1, n: slot + 1 });

// One line of the save confirmation for an entry of draftChanges().
export function changeText(c, deck, t) {
  switch (c.kind) {
    case "hold":
    case "homeHold": {
      const key = c.where ? place(c.where, t) : slotName(c.slot, t);
      return t("change.line", { where: key + " · " + t("press.hold"), from: actionName(c.from, deck, t),
        to: actionName(c.to, deck, t) ?? t("profiles.none") });
    }
    case "assign":
      return t("change.line", { where: slotName(c.slot, t), from: assignName(c.slot, c.from, deck, t), to: assignName(c.slot, c.to, deck, t) });
    case "home": return t("change.line", { where: place(c.where, t), from: homeName(c.from, deck, t), to: homeName(c.to, deck, t) });
    case "cover": return coverText(c, t);
    case "trash": return t("change.trash", c);
    case "purge": return t("change.purge", c);
    default: return "";
  }
}
