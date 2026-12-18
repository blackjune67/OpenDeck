// Single-choice fields under react-test-renderer. The shared Select (src/shared/ui/Select.jsx)
// is a combobox button whose list sits beside it; tests drive it as a user does: open, then
// click a choice. A native <select> still gets its change event.
import { act } from "react-test-renderer";

export const isSelect = (n) => (n.type === "button" && n.props.role === "combobox") || n.type === "select";
const text = (n) => (typeof n === "string" ? n : (n.children || []).map(text).join(""));

// The rows of a field's list: { value, label, node }.
export function choices(field, root) {
  if (field.type === "select") {
    return field.findAllByType("option").map((node) => ({ value: String(node.props.value), label: text(node), node }));
  }
  const list = root.findAll((n) => n.props?.id === field.props["aria-controls"] && n.props.role === "listbox")[0];
  return list.findAll((n) => n.props?.role === "option" && typeof n.type === "string")
    .map((node) => ({ value: node.props["data-value"], label: text(node.findAll((c) => c.props?.className === "select-option-label")[0]), node }));
}

// Open the list and commit `value`. "page:3" picks "page:" and types 3 in the number beside it.
export async function choose(field, value, root) {
  if (field.type === "select") {
    await act(async () => { field.props.onChange({ target: { value } }); });
    return;
  }
  await act(async () => { field.props.onClick(); });
  const rows = choices(field, root);
  const row = rows.find((c) => c.value === String(value));
  if (row) {
    await act(async () => { row.node.props.onClick(); });
    return;
  }
  const [base, arg] = String(value).split(/:(.*)/s);
  const prefixed = arg !== undefined && rows.find((c) => c.value === base + ":");
  if (!prefixed) throw new Error(`no choice ${value} in ${field.props["aria-label"] ?? field.props.id}`);
  await act(async () => { prefixed.node.props.onClick(); });
  let box = field.parent;
  while (box && !(box.type === "span" && box.props.className?.split(" ").includes("picker"))) box = box.parent;
  const number = box.findAll((n) => n.type === "input" && n.props.type === "number")[0];
  await act(async () => { number.props.onChange({ target: { value: arg } }); });
}

// The app picker's button (it opens a listbox too, but is not a Select).
export const appMenu = (root) => root.findAll((n) => n.type === "button" && n.props["aria-haspopup"] === "listbox" && n.props.role !== "combobox")[0];
