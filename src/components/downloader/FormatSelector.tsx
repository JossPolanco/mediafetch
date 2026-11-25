import { FORMAT_OPTIONS, type DownloadFormat } from "./types";
import { Film, Headphones } from "lucide-react";
import { m } from "motion/react";

interface FormatSelectorProps {
	value: DownloadFormat;
	disabled?: boolean;
	onChange: (format: DownloadFormat) => void;
}

export function FormatSelector({
	value,
	disabled = false,
	onChange,
}: FormatSelectorProps) {
	const activeIndex = Math.max(
		0,
		FORMAT_OPTIONS.findIndex((option) => option.value === value),
	);

	return (
		<div
			role="radiogroup"
			aria-label="Formato de descarga"
			className="relative grid grid-cols-3 rounded-2xl border border-base-300/80 bg-base-100/80 p-1.5"
		>
			{/* Single GPU-composited sliding pill (translateX only) */}
			<m.span
				aria-hidden="true"
				initial={false}
				animate={{ x: `${activeIndex * 100}%` }}
				transition={{
					type: "spring",
					stiffness: 460,
					damping: 36,
					mass: 0.78,
				}}
				className="pointer-events-none absolute inset-y-1.5 left-1.5 w-[calc((100%-0.75rem)/3)] rounded-xl bg-primary shadow-xs shadow-primary/25 will-change-transform"
			/>

			{FORMAT_OPTIONS.map((option) => {
				const isSelected = value === option.value;
				const Icon = option.kind === "audio" ? Headphones : Film;

				return (
					<button
						key={option.value}
						type="button"
						role="radio"
						aria-checked={isSelected}
						disabled={disabled}
						onClick={() => onChange(option.value)}
						className={`relative z-10 flex min-h-12 flex-col items-center justify-center gap-0.5 rounded-xl px-2 py-2 text-center transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary disabled:cursor-not-allowed disabled:opacity-50 sm:flex-row sm:gap-2 ${isSelected
							? "text-primary-content"
							: "text-base-content/70 hover:text-base-content"
							}`}
					>
						<Icon className="h-4 w-4 shrink-0" />
						<span className="text-sm font-bold leading-none">
							{option.shortLabel}
						</span>
						<span
							className={`text-[10px] font-medium leading-none sm:text-[11px] ${isSelected ? "text-primary-content/80" : "text-base-content/45"
								}`}
						>
							{option.sublabel}
						</span>
					</button>
				);
			})}
		</div>
	);
}
