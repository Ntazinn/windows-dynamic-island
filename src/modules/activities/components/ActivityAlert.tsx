import { Badge } from "../../../components/Glyph";
import { AlertText } from "../../../components/island/alert";
import type { Activity } from "../types";

/** An alert (a notification, the CPU maxed out, low battery…) as one line: badge, title, its first detail. */
export function ActivityAlert({ activity: a }: { activity: Activity }) {
	const permission = a.source === "permission";
	return (
		<div
			className={
				permission
					? "flex w-full items-center gap-3 rounded-[14px] border border-[#FF9F0A]/70 bg-[#FF9F0A]/12 px-2 py-1.5 shadow-[0_0_18px_rgba(255,159,10,0.25)]"
					: "contents"
			}
		>
			<Badge icon={a.icon} image={a.image} color={a.color ?? "#ffffff"} size={36} radius={11} glyphSize={17} />
			<AlertText title={a.title || " "} subtitle={a.subtitle ?? a.caption} />
			{a.progress != null && (
				<span className="flex-none pr-1 text-[12.5px] font-semibold text-text-dim tabular-nums">
					{Math.round(a.progress * 100)}%
				</span>
			)}
		</div>
	);
}
