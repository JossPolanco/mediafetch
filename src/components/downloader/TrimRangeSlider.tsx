import { formatSecondsToTimestamp, parseTimestampToSeconds } from "./types";

export interface TrimRangeSliderProps {
	durationSeconds: number;
	startTime: string;
	endTime: string;
	disabled: boolean;
	tabIndex: number;
	onChange: (nextStart: string, nextEnd: string) => void;
}

export function TrimRangeSlider({ durationSeconds, startTime, endTime, disabled, tabIndex, onChange, }: TrimRangeSliderProps) {
	const maxSecs = Math.max(1, Math.floor(durationSeconds));
	const parsedStart = startTime.trim()
		? parseTimestampToSeconds(startTime)
		: 0;
	const parsedEnd = endTime.trim()
		? parseTimestampToSeconds(endTime)
		: maxSecs;

	const currentStart = Math.min(
		Math.max(0, Math.floor(parsedStart ?? 0)),
		Math.max(0, maxSecs - 1),
	);
	const currentEnd = Math.max(
		currentStart + 1,
		Math.min(maxSecs, Math.ceil(parsedEnd ?? maxSecs)),
	);

	const startPercent = (currentStart / maxSecs) * 100;
	const endPercent = (currentEnd / maxSecs) * 100;
	const clipDuration = Math.max(1, currentEnd - currentStart);
	const isTrimmed = currentStart > 0 || currentEnd < maxSecs;

	const handleStartSliderChange = (rawVal: string) => {
		const nextStart = Math.min(Number(rawVal), currentEnd - 1);
		const formattedStart =
			nextStart <= 0 && currentEnd >= maxSecs
				? ""
				: formatSecondsToTimestamp(nextStart);
		const formattedEnd =
			currentEnd >= maxSecs && nextStart <= 0
				? ""
				: currentEnd >= maxSecs
					? ""
					: formatSecondsToTimestamp(currentEnd);
		onChange(formattedStart, formattedEnd);
	};

	const handleEndSliderChange = (rawVal: string) => {
		const nextEnd = Math.max(Number(rawVal), currentStart + 1);
		const formattedStart =
			currentStart <= 0 ? "" : formatSecondsToTimestamp(currentStart);
		const formattedEnd =
			nextEnd >= maxSecs ? "" : formatSecondsToTimestamp(nextEnd);
		onChange(formattedStart, formattedEnd);
	};

	return (
		<div className="space-y-2 rounded-xl border border-base-300/70 bg-base-200/65 px-3 py-2.5">
			<div className="flex items-center justify-between gap-2 text-[11px]">
				<span className="font-mono font-semibold text-base-content/75">
					{formatSecondsToTimestamp(currentStart)} –{" "}
					{formatSecondsToTimestamp(currentEnd)}
				</span>
				<span
					className={`rounded-md px-1.5 py-0.5 font-mono text-[10px] font-semibold ${isTrimmed
							? "bg-primary/15 text-primary"
							: "bg-base-300/70 text-base-content/55"
						}`}
				>
					{isTrimmed
						? `Recorte: ${formatSecondsToTimestamp(clipDuration)}`
						: `Completo: ${formatSecondsToTimestamp(maxSecs)}`}
				</span>
			</div>

			<div className="relative flex h-6 items-center">
				{/* Base track */}
				<div className="h-1.5 w-full rounded-full bg-base-300" />

				{/* Active selected range */}
				<div
					className="pointer-events-none absolute h-1.5 rounded-full bg-primary"
					style={{
						left: `${startPercent}%`,
						width: `${Math.max(0, endPercent - startPercent)}%`,
					}}
				/>

				{/* Start thumb */}
				<input
					type="range"
					min={0}
					max={maxSecs}
					step={1}
					value={currentStart}
					disabled={disabled}
					tabIndex={tabIndex}
					aria-label="Tiempo de inicio del recorte"
					onChange={(e) => handleStartSliderChange(e.target.value)}
					className="pointer-events-none absolute inset-0 h-full w-full appearance-none bg-transparent [&::-moz-range-thumb]:pointer-events-auto [&::-moz-range-thumb]:h-4 [&::-moz-range-thumb]:w-4 [&::-moz-range-thumb]:cursor-pointer [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-2 [&::-moz-range-thumb]:border-base-100 [&::-moz-range-thumb]:bg-primary [&::-moz-range-thumb]:shadow-sm [&::-webkit-slider-thumb]:pointer-events-auto [&::-webkit-slider-thumb]:h-4 [&::-webkit-slider-thumb]:w-4 [&::-webkit-slider-thumb]:cursor-pointer [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:border-2 [&::-webkit-slider-thumb]:border-base-100 [&::-webkit-slider-thumb]:bg-primary [&::-webkit-slider-thumb]:shadow-sm disabled:opacity-50"
					style={{ zIndex: currentStart > maxSecs - 10 ? 20 : 10 }}
				/>

				{/* End thumb */}
				<input
					type="range"
					min={0}
					max={maxSecs}
					step={1}
					value={currentEnd}
					disabled={disabled}
					tabIndex={tabIndex}
					aria-label="Tiempo de fin del recorte"
					onChange={(e) => handleEndSliderChange(e.target.value)}
					className="pointer-events-none absolute inset-0 h-full w-full appearance-none bg-transparent [&::-moz-range-thumb]:pointer-events-auto [&::-moz-range-thumb]:h-4 [&::-moz-range-thumb]:w-4 [&::-moz-range-thumb]:cursor-pointer [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-2 [&::-moz-range-thumb]:border-base-100 [&::-moz-range-thumb]:bg-primary [&::-moz-range-thumb]:shadow-sm [&::-webkit-slider-thumb]:pointer-events-auto [&::-webkit-slider-thumb]:h-4 [&::-webkit-slider-thumb]:w-4 [&::-webkit-slider-thumb]:cursor-pointer [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:border-2 [&::-webkit-slider-thumb]:border-base-100 [&::-webkit-slider-thumb]:bg-primary [&::-webkit-slider-thumb]:shadow-sm disabled:opacity-50"
					style={{ zIndex: 15 }}
				/>
			</div>
		</div>
	);
}
