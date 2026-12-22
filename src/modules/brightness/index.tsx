import { SunIcon } from "lucide-react";
/**
 * Monitor brightness over DDC/CI, one slider per physical monitor
 * (primary first). A monitor that refuses DDC/CI shows as unavailable
 * with its slider disabled. Backend: `src-tauri/src/providers/brightness.rs`.
 */
import { useEffect, useState } from "react";
import { Empty } from "../../components/ui/text";
import { providerAction, useProvider } from "../../core/bridge";
import { useT } from "../../core/i18n";
import type { IslandModule, ModuleView } from "../../core/types";

export const BRIGHTNESS_PROVIDER = "brightness";

interface MonitorBrightness {
	name: string;
	primary: boolean;
	brightness: number | null;
	supported: boolean;
}

interface BrightnessState {
	monitors: MonitorBrightness[];
}

export const brightnessModule: IslandModule = {
	id: "brightness",
	title: "brightness.title",
	settingsIcon: <SunIcon size={14} />,
	useView(): ModuleView {
		const state = useProvider<BrightnessState>(BRIGHTNESS_PROVIDER);
		const monitors = state?.monitors ?? [];
		return {
			active: false,
			priority: 0,
			accent: "#FFD60A",
			icon: <SunIcon size={14} color="#FFD60A" />,
			expanded: <BrightnessPanel monitors={monitors} />,
			expandedSize: { width: 400, height: monitors.length > 1 ? 190 : 140 },
		};
	},
};

function BrightnessPanel({ monitors }: { monitors: MonitorBrightness[] }) {
	const t = useT();
	// The panel is open: re-read the monitors' real values over DDC/CI.
	useEffect(() => {
		providerAction(BRIGHTNESS_PROVIDER, "refresh");
	}, []);
	if (!monitors.length) return <Empty>{t("brightness.loading")}</Empty>;
	return (
		<div className="flex h-full flex-col justify-center gap-3 px-1">
			{monitors.map((monitor, index) => (
				<MonitorSlider
					// biome-ignore lint/suspicious/noArrayIndexKey: monitors have no identity besides their position
					key={index}
					index={index}
					monitor={monitor}
					label={
						monitor.primary
							? t("brightness.main")
							: monitors.length === 2
								? t("brightness.side")
								: t("brightness.monitor", { n: index + 1 })
					}
				/>
			))}
			<p className="text-[11px] text-text-faint">{t("brightness.hint")}</p>
		</div>
	);
}

function MonitorSlider({
	index,
	monitor,
	label,
}: {
	index: number;
	monitor: MonitorBrightness;
	label: string;
}) {
	// The level while dragging; DDC/CI is slow, so it is sent on release.
	const [dragging, setDragging] = useState<number | null>(null);
	const shown = dragging ?? monitor.brightness;
	const commit = () => {
		if (dragging !== null && dragging !== monitor.brightness) {
			providerAction(BRIGHTNESS_PROVIDER, "set", { index, value: dragging });
		}
		setDragging(null);
	};
	return (
		<label className="flex items-center gap-3">
			<span className="w-24 flex-none text-[13px] font-[650]">
				{label}
				{monitor.name && monitor.name !== "Generic PnP Monitor" && (
					<span className="block truncate text-[11px] font-normal text-text-faint">{monitor.name}</span>
				)}
			</span>
			<input
				type="range"
				className="min-w-0 flex-1 accent-(--accent)"
				min={0}
				max={100}
				step={1}
				value={shown ?? 0}
				disabled={!monitor.supported}
				aria-label={label}
				onChange={(e) => setDragging(Number(e.currentTarget.value))}
				onPointerUp={commit}
				onKeyUp={commit}
				onBlur={commit}
			/>
			<output className="w-12 flex-none text-right text-[13px] text-text-dim tabular-nums">
				{monitor.supported && shown !== null ? `${shown}%` : "—"}
			</output>
		</label>
	);
}
