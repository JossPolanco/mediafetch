import { buildFormatOptionsFromResolutions, type DownloadFormat, } from "./types";
import { Film, Headphones, Loader2 } from "lucide-react";
import { m } from "motion/react";
import { useMemo } from "react";

interface FormatSelectorProps {
	value: DownloadFormat;
	disabled?: boolean;
	availableResolutions?: readonly number[] | null;
	isLoadingResolutions?: boolean;
	onChange: (format: DownloadFormat) => void;
}

export function FormatSelector({ value, disabled = false, availableResolutions, isLoadingResolutions = false, onChange, }: FormatSelectorProps) {
	const options = useMemo(
		() => buildFormatOptionsFromResolutions(availableResolutions),
		[availableResolutions],
	);

	const isDefaultThree = options.length === 3;
	const activeIndex = Math.max(
		0,
		options.findIndex((option) => option.value === value),
	);

	if (isDefaultThree) {
		return (
			<div className="space-y-1.5">
				<div
					role="radiogroup"
					aria-label="Formato de descarga"
					className="relative grid grid-cols-3 rounded-2xl border border-base-300/80 bg-base-100/80 p-1.5"
				>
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

					{options.map((option) => {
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
									className={`text-[10px] font-medium leading-none sm:text-[11px] ${isSelected
										? "text-primary-content/80"
										: "text-base-content/45"
										}`}
								>
									{option.sublabel}
								</span>
							</button>
						);
					})}
				</div>

				{isLoadingResolutions && (
					<p className="flex items-center gap-1.5 px-1 text-[11px] text-base-content/50">
						<Loader2 className="h-3 w-3 animate-spin text-primary" />
						<span>Detectando resoluciones reales disponibles...</span>
					</p>
				)}
			</div>
		);
	}

	return (
		<div className="space-y-1.5">
			<div
				role="radiogroup"
				aria-label="Formato y resolución de descarga"
				className="grid grid-cols-3 gap-1.5 rounded-2xl border border-base-300/80 bg-base-100/80 p-1.5 sm:grid-cols-6"
			>
				{options.map((option) => {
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
							className={`flex min-h-12 flex-col items-center justify-center gap-0.5 rounded-xl px-2 py-2 text-center transition-all duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary disabled:cursor-not-allowed disabled:opacity-50 ${isSelected
								? "bg-primary text-primary-content shadow-xs shadow-primary/25"
								: "text-base-content/70 hover:bg-base-200/80 hover:text-base-content"
								}`}
						>
							<span className="inline-flex items-center gap-1 text-xs font-bold leading-none sm:text-sm">
								<Icon className="h-3.5 w-3.5 shrink-0" />
								<span>{option.shortLabel}</span>
							</span>
							<span
								className={`text-[10px] font-medium leading-none ${isSelected
									? "text-primary-content/80"
									: "text-base-content/45"
									}`}
							>
								{option.sublabel}
							</span>
						</button>
					);
				})}
			</div>

			{isLoadingResolutions && (
				<p className="flex items-center gap-1.5 px-1 text-[11px] text-base-content/50">
					<Loader2 className="h-3 w-3 animate-spin text-primary" />
					<span>Actualizando resoluciones disponibles...</span>
				</p>
			)}
		</div>
	);
}
