import { AlertCircle, CheckCircle2, Download, FolderCheck, Loader2, X, } from "lucide-react";
import type { DownloadStage, DownloadState } from "./types";

interface DownloadStatusProps {
	state: DownloadState;
	onDismiss?: () => void;
}

const STAGE_LABELS: Record<Exclude<DownloadStage, "idle">, string> = {
	starting: "Iniciando",
	converting: "Convirtiendo",
	downloading: "Descargando",
	completed: "Completado",
	error: "Error",
};

function formatMegabytes(bytes: number): string {
	return `${(bytes / 1_048_576).toFixed(2)} MB`;
}

export function DownloadStatus({ state, onDismiss }: DownloadStatusProps) {
	if (state.stage === "idle") {
		return null;
	}

	const isError = state.stage === "error";
	const isCompleted = state.stage === "completed";
	const isWorking =
		state.stage === "starting" ||
		state.stage === "converting" ||
		state.stage === "downloading";

	const containerStyle = isError
		? "border-error/40 bg-error/10 text-base-content"
		: isCompleted
			? "border-success/40 bg-success/10 text-base-content"
			: "border-primary/30 bg-primary/5 text-base-content";

	const badgeStyle = isError
		? "badge-error"
		: isCompleted
			? "badge-success"
			: "badge-primary";

	const progressValue =
		state.progress !== null
			? Math.max(0, Math.min(100, Math.round(state.progress)))
			: null;

	return (
		<section
			aria-live="polite"
			className={`rounded-2xl border p-4 transition-all ${containerStyle}`}
		>
			<div className="flex items-start justify-between gap-3">
				<div className="flex min-w-0 items-start gap-3">
					<div className="mt-0.5 shrink-0">
						{isError ? (
							<AlertCircle className="h-5 w-5 text-error" />
						) : isCompleted ? (
							<CheckCircle2 className="h-5 w-5 text-success" />
						) : state.stage === "downloading" ? (
							<Download className="h-5 w-5 animate-bounce text-primary" />
						) : (
							<Loader2 className="h-5 w-5 animate-spin text-primary" />
						)}
					</div>

					<div className="min-w-0 flex-1 space-y-1">
						<div className="flex flex-wrap items-center gap-2">
							<span className={`badge badge-sm font-semibold ${badgeStyle}`}>
								{STAGE_LABELS[state.stage]}
							</span>
							{progressValue !== null && !isError && (
								<span className="font-mono text-xs font-semibold text-base-content/75">
									{progressValue}%
								</span>
							)}
							{state.downloadedBytes !== null && state.downloadedBytes > 0 && (
								<span className="font-mono text-xs text-base-content/60">
									{formatMegabytes(state.downloadedBytes)}
									{state.totalBytes
										? ` / ${formatMegabytes(state.totalBytes)}`
										: ""}
								</span>
							)}
						</div>

						<p className="wrap-break-words text-sm font-medium text-base-content">
							{state.error ?? state.message}
						</p>
					</div>
				</div>

				{(isError || isCompleted) && onDismiss && (
					<button
						type="button"
						onClick={onDismiss}
						aria-label="Cerrar notificación de estado"
						className="btn btn-ghost btn-xs btn-circle shrink-0"
					>
						<X className="h-4 w-4" />
					</button>
				)}
			</div>

			{isWorking && (
				<div className="mt-3">
					{progressValue !== null ? (
						<progress
							className="progress progress-primary w-full"
							value={progressValue}
							max={100}
						/>
					) : (
						<progress className="progress progress-primary w-full" />
					)}
				</div>
			)}

			{isCompleted && state.filePath && (
				<div className="mt-3 flex items-start gap-2 rounded-xl bg-base-200/80 p-2.5 text-xs text-base-content/80">
					<FolderCheck className="mt-0.5 h-4 w-4 shrink-0 text-success" />
					<div className="min-w-0 flex-1">
						<p className="font-semibold text-base-content">
							Guardado en Descargas:
						</p>
						<p className="mt-0.5 break-all font-mono text-[11px] opacity-80">
							{state.filePath}
						</p>
					</div>
				</div>
			)}
		</section>
	);
}
