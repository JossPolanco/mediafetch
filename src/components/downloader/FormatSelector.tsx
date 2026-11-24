import { FORMAT_OPTIONS, type DownloadFormat } from "./types";
import { Film, Music } from "lucide-react";

interface FormatSelectorProps {
	value: DownloadFormat;
	disabled?: boolean;
	onChange: (format: DownloadFormat) => void;
}

export function FormatSelector({ value, disabled = false, onChange, }: FormatSelectorProps) {
	return (
		<fieldset className="space-y-2">
			<legend className="text-xs font-semibold uppercase tracking-wider text-base-content/70">
				Formato de salida
			</legend>
			<div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
				{FORMAT_OPTIONS.map((option) => {
					const isSelected = value === option.value;
					const Icon = option.kind === "audio" ? Music : Film;

					return (
						<button
							key={option.value}
							type="button"
							disabled={disabled}
							aria-pressed={isSelected}
							onClick={() => onChange(option.value)}
							className={`flex items-center gap-3 rounded-2xl border p-3.5 text-left transition-all sm:flex-col sm:items-start sm:gap-2 ${isSelected
								? "border-primary bg-primary/10 text-primary shadow-xs"
								: "border-base-300 bg-base-100/60 text-base-content hover:border-primary/40 hover:bg-base-100"
								} disabled:cursor-not-allowed disabled:opacity-50`}
						>
							<div className="flex w-full items-center justify-between gap-2">
								<span
									className={`inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl ${isSelected
										? "bg-primary text-primary-content"
										: "bg-base-300/70 text-base-content/75"
										}`}
								>
									<Icon className="h-4 w-4" />
								</span>
								<span
									className={`badge badge-sm font-mono font-semibold ${isSelected ? "badge-primary" : "badge-ghost"
										}`}
								>
									{option.extension}
								</span>
							</div>
							<div className="min-w-0 flex-1 sm:w-full">
								<p className="text-sm font-bold leading-tight text-base-content">
									{option.label}
								</p>
								<p className="mt-0.5 text-xs text-base-content/60">
									{option.description}
								</p>
							</div>
						</button>
					);
				})}
			</div>
		</fieldset>
	);
}
