// The settings tab to show: remembered between visits, and changed from other pages (a link
// that should land on Machines) even while the settings page is already open.
export const TAB_KEY = "opendeck.settingsTab";
export const TAB_EVENT = "opendeck:settings-tab";

export function openSettingsTab(id) {
  try { globalThis.localStorage?.setItem(TAB_KEY, id); } catch { /* storage off */ }
  try { globalThis.dispatchEvent?.(new CustomEvent(TAB_EVENT, { detail: id })); } catch { /* no window */ }
}
