import { openSettingsTab } from "../../shared/settingsTab.js";

// Links about a machine land on Settings → Machines, also when Settings is already open.
export const openMachineSettings = () => openSettingsTab("machines");
