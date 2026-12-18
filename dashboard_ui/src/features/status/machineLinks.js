// The settings page opens the tab it last showed; send the person straight to Machines.
export function openMachineSettings() {
  try { globalThis.localStorage?.setItem("opendeck.settingsTab", "machines"); } catch { /* storage off */ }
}
