import { ChevronLeftIcon, ChevronRightIcon } from "lucide-react";
import type { ReactNode } from "react";
import type { Appearance } from "../../core/appearance";
import { cn } from "../../core/cn";
import { type IslandController, LAUNCHER } from "../../core/useIslandController";
import { IdleClock } from "../IdleClock";
import type { Variant } from "./geometry";
import { Launcher } from "./Launcher";
import { PageDots } from "./PageDots";
import { Tabs } from "./Tabs";

/**
 * What fills the island in its current mode. `key` changes whenever the
 * content does, so the swap animates.
 */
export function islandContent(ctl: IslandController, look: Appearance, v: Variant): { key: string; node: ReactNode } {
	const { mode, primary, focused } = ctl;
	const windows = look.style === "windows";

	if (mode === "compact" && primary?.view.compact) {
		return {
			key: `compact:${primary.module.id}`,
			node: (
				<div className="flex h-full items-center justify-between pr-3 pl-2">
					<div className="flex min-w-0 items-center gap-2">{primary.view.compact.left}</div>
					<div className="flex min-w-0 items-center justify-end gap-2">{primary.view.compact.right}</div>
				</div>
			),
		};
	}

	if (mode === "alert" && focused?.view.alert) {
		return {
			key: `alert:${focused.module.id}`,
			node: <div className="flex h-full items-center gap-3 px-3">{focused.view.alert.content}</div>,
		};
	}

	if ((mode === "expanded" || mode === "peek") && (focused || ctl.launcher)) {
		// The tab bar is part of dual navigation: it shows whenever the island
		// is open (expanded or peek), in every module.
		const tabs =
			(look.pageDots ? (
				<PageDots entries={ctl.tabs} current={ctl.barTab} onSelect={ctl.setTab} transition={v.shellSpring} />
			) : (
				<Tabs
					entries={ctl.tabs}
					current={ctl.barTab}
					onSelect={ctl.setTab}
					iconsOnly={windows}
					bottom={v.tabsAtBottom}
					transition={v.shellSpring}
					extra={ctl.launcher ? undefined : focused?.view.tabBarExtra}
					pinned={ctl.pinned}
					onPin={ctl.setPinned}
				/>
			));
		// Dual navigation: the bottom/top tabs stay for jumping straight to a
		// far module, and side arrows step to the neighbouring module in the
		// same visual order, cyclically. The arrows live in the app shell, so
		// they work in every module, native and plugin alike.
		const tabIds = ctl.tabs.map((e) => e.module.id);
		const currentIndex = tabIds.indexOf(ctl.barTab ?? "");
		const step = (delta: number) => {
			if (tabIds.length < 2) return;
			const from = currentIndex >= 0 ? currentIndex : 0;
			ctl.setTab(tabIds[(from + delta + tabIds.length) % tabIds.length]);
		};
		const arrowClass =
			"absolute top-1/2 z-10 grid h-8 w-5 -translate-y-1/2 place-items-center rounded-full text-white/35 transition hover:bg-white/10 hover:text-white/90";
		const arrows = !ctl.launcher && tabIds.length > 1 && (
			<>
				<button type="button" aria-label="Previous module" className={cn(arrowClass, "left-0.5")} onClick={() => step(-1)}>
					<ChevronLeftIcon size={16} />
				</button>
				<button type="button" aria-label="Next module" className={cn(arrowClass, "right-0.5")} onClick={() => step(1)}>
					<ChevronRightIcon size={16} />
				</button>
			</>
		);
		return {
			key: ctl.launcher ? `big:${LAUNCHER}` : `big:${focused?.module.id}`,
			node: (
				<div
					className={cn(
						"relative flex h-full flex-col px-6 pt-3.5 pb-4.5",
						v.tabsAtBottom && "pb-2",
						look.pageDots && "pb-1.5",
					)}
				>
					{arrows}
					{/* Tabs never shrink or get covered: module content is clipped
					    to its own area instead of spilling over the tab bar. */}
					{!v.tabsAtBottom && <div className="relative z-20 shrink-0">{tabs}</div>}
					<div className="min-h-0 flex-1 overflow-hidden">
						{ctl.launcher ? <Launcher entries={ctl.entries} onSelect={ctl.setTab} /> : focused?.view.expanded}
					</div>
					{v.tabsAtBottom && <div className="relative z-20 shrink-0">{tabs}</div>}
				</div>
			),
		};
	}

	// The taskbar has its own clock: at rest the island is just its glyph, a tiny island.
	if (v.docked && (mode === "idle" || mode === "swallowed")) {
		return {
			key: "dock",
			node: (
				<div className="grid h-full place-items-center">
					<span className="h-2 w-5 rounded-full bg-white/80 shadow-[0_0_0_1px_rgba(255,255,255,0.12)]" />
				</div>
			),
		};
	}

	if (windows && look.idleClock && (mode === "idle" || mode === "swallowed")) {
		return { key: "clock", node: <IdleClock /> };
	}

	return { key: "idle", node: null };
}
