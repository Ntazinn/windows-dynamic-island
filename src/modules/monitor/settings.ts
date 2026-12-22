import type { SettingDef } from "../../core/settings";

/** Also read by the backend (`src-tauri/src/providers/monitor/mod.rs`). */
export const systemMonitorSettings = {
	alerts: {
		key: "monitor.alerts",
		label: "monitor.alerts.label",
		description: "monitor.alerts.desc",
		default: true,
	},
	/** Fixed MB/s network unit (off = auto B/s, KB/s, MB/s, GB/s). */
	networkMb: {
		key: "monitor.networkMb",
		label: "monitor.networkMb.label",
		description: "monitor.networkMb.desc",
		default: true,
	},
	showBubble: {
		key: "monitor.showBubble",
		label: "monitor.showBubble.label",
		description: "monitor.showBubble.desc",
		default: false,
	},
} satisfies Record<string, SettingDef>;
