import { AlertCircle, Check, CheckCircle2, Copy, Download, FolderCheck, Loader2, X, } from "lucide-react";
import type { DownloadStage, DownloadState } from "./types";
import { AnimatePresence, m } from "motion/react";
import { useState } from "react";

interface DownloadStatusProps {
	state: DownloadState;
	onDismiss?: () => void;
}

const STAGE_LABELS: Record<Exclude<DownloadStage, "idle">, string> = {
	starting: "Iniciando",
	converting: "Convirtiendo",
	downloading: "Descargando",
	completed: "Listo",
	error: "Error",
};

function formatMegabytes(bytes: number): string {
	return `${(bytes / 1_048_576).toFixed(1)} MB`;
}

export function DownloadStatus({ state, onDismiss }: DownloadStatusProps) {
	const [copiedPath, setCopiedPath] = useState(false);

	const isVisible = state.stage !== "idle";
	const isError = state.stage === "error";
	const isCompleted = state.stage === "completed";
	const isWorking =
		state.stage === "starting" ||
		state.stage === "converting" ||
		state.stage === "downloading";

	const progressValue =
		state.progress !== null
			? Math.max(0, Math.min(100, Math.round(state.progress)))
			: null;

	const handleCopyPath = async () => {
		if (!state.filePath) return;
		try {
			await navigator.clipboard.writeText(state.filePath);
			setCopiedPath(true);
			window.setTimeout(() => setCopiedPath(false), 1600);
		} catch {
			// Ignore clipboard errors in restricted WebViews
		}
	};

	const borderTone = isError
		? "border-error/35 bg-error/10"
		: isCompleted
			? "border-success/35 bg-success/10"
			: "border-primary/30 bg-base-200";

	return (
		<AnimatePresence initial={false}>
			{isVisible && state.stage !== "idle" && (
				<m.section
					key="download-status"
					aria-live="polite"
					initial={{ opacity: 0, y: 6 }}
					animate={{ opacity: 1, y: 0 }}
					exit={{ opacity: 0, y: -4 }}
					transition={{ duration: 0.18, ease: "easeOut" }}
					className={`rounded-2xl border p-3.5 text-base-content will-change-transform ${borderTone}`}
				>
					<div className="flex items-start justify-between gap-2.5">
						<div className="flex min-w-0 items-start gap-2.5">
							<div
								className={`mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-xl ${isError
										? "bg-error/15 text-error"
										: isCompleted
											? "bg-success/15 text-success"
											: "bg-primary/15 text-primary"
									}`}
							>
								{isError ? (
									<AlertCircle className="h-4 w-4" />
								) : isCompleted ? (
									<CheckCircle2 className="h-4 w-4" />
								) : state.stage === "downloading" ? (
									<Download className="h-4 w-4" />
								) : (
									<Loader2 className="h-4 w-4 animate-spin" />
								)}
							</div>

							<div className="min-w-0 flex-1">
								<div className="flex flex-wrap items-center gap-2">
									<span className="text-xs font-bold">
										{STAGE_LABELS[state.stage]}
									</span>
									{progressValue !== null && !isError && (
										<span className="font-mono text-xs font-bold text-primary">
											{progressValue}%
										</span>
									)}
									{state.downloadedBytes !== null &&
										state.downloadedBytes > 0 && (
											<span className="font-mono text-[11px] text-base-content/55">
												{formatMegabytes(state.downloadedBytes)}
												{state.totalBytes
													? ` / ${formatMegabytes(state.totalBytes)}`
													: ""}
											</span>
										)}
								</div>

								<p className="mt-0.5 wrap-break-words text-xs text-base-content/75">
									{state.error ?? state.message}
								</p>
							</div>
						</div>

						{(isError || isCompleted) && onDismiss && (
							<button
								type="button"
								onClick={onDismiss}
								aria-label="Cerrar estado"
								className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
							>
								<X className="h-4 w-4" />
							</button>
						)}
					</div>

					{/* GPU-composited progress bar (scaleX only) */}
					{isWorking && (
						<div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-base-300/80">
							{progressValue !== null && progressValue > 0 ? (
								<m.div
									initial={{ scaleX: 0 }}
									animate={{ scaleX: progressValue / 100 }}
									transition={{ duration: 0.2, ease: "easeOut" }}
									className="h-full w-full origin-left rounded-full bg-primary will-change-transform"
								/>
							) : (
								<m.div
									initial={{ x: "-100%" }}
									animate={{ x: "200%" }}
									transition={{
										repeat: Number.POSITIVE_INFINITY,
										duration: 1.2,
										ease: "easeInOut",
									}}
									className="h-full w-2/5 rounded-full bg-primary will-change-transform"
								/>
							)}
						</div>
					)}

					{isCompleted && state.filePath && (
						<div className="mt-2.5 flex items-center justify-between gap-2 rounded-xl bg-base-200/80 px-3 py-2 text-xs">
							<div className="flex min-w-0 items-center gap-2">
								<FolderCheck className="h-4 w-4 shrink-0 text-success" />
								<span className="truncate font-mono text-[11px] text-base-content/70">
									{state.filePath}
								</span>
							</div>

							<button
								type="button"
								onClick={handleCopyPath}
								aria-label="Copiar ruta"
								className="inline-flex shrink-0 items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-semibold text-base-content/70 transition-colors hover:bg-base-300/70 hover:text-base-content"
							>
								{copiedPath ? (
									<>
										<Check className="h-3.5 w-3.5 text-success" />
										<span className="text-success">Copiado</span>
									</>
								) : (
									<>
										<Copy className="h-3.5 w-3.5" />
										<span>Copiar</span>
									</>
								)}
							</button>
						</div>
					)}
				</m.section>
			)}
		</AnimatePresence>
	);
}
