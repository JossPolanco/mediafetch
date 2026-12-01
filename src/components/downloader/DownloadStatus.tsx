import { AlertCircle, Ban, Check, CheckCircle2, Copy, Download, ExternalLink, FolderCheck, Loader2, Pause, Play, Share2, Trash2, X, } from "lucide-react";
import { openAndroidFile, shareAndroidFile } from "./androidBridge";
import type { DownloadStage, DownloadState } from "./types";
import { useEffect, useRef, useState } from "react";
import { AnimatePresence, m } from "motion/react";

interface DownloadStatusProps {
	state: DownloadState;
	onDismiss?: () => void;
	onCancel?: () => void;
	onPause?: () => void;
	onResume?: () => void;
}

const STAGE_LABELS: Record<Exclude<DownloadStage, "idle">, string> = {
	starting: "Iniciando",
	converting: "Convirtiendo",
	downloading: "Descargando",
	paused: "En pausa",
	completed: "Listo",
	cancelled: "Cancelada",
	error: "Error",
};

function formatMegabytes(bytes: number): string {
	return `${(bytes / 1_048_576).toFixed(1)} MB`;
}

export function DownloadStatus({ state, onDismiss, onCancel, onPause, onResume, }: DownloadStatusProps) {
	const [copiedPath, setCopiedPath] = useState(false);
	const [confirmCancelOpen, setConfirmCancelOpen] = useState(false);
	const cancelMenuRef = useRef<HTMLDivElement>(null);

	const isVisible = state.stage !== "idle";
	const isError = state.stage === "error";
	const isCompleted = state.stage === "completed";
	const isCancelled = state.stage === "cancelled";
	const isPaused = state.stage === "paused";
	const isWorking =
		state.stage === "starting" ||
		state.stage === "converting" ||
		state.stage === "downloading";
	const isActive = isWorking || isPaused;
	const canPauseResume =
		(state.stage === "downloading" && Boolean(onPause)) ||
		(state.stage === "paused" && Boolean(onResume));

	// Cierra el panel de confirmación cuando la descarga ya no está activa
	useEffect(() => {
		if (!isActive) {
			setConfirmCancelOpen(false);
		}
	}, [isActive]);

	// Cierra el panel si se hace clic fuera
	useEffect(() => {
		if (!confirmCancelOpen) return;
		const handleClickOutside = (event: MouseEvent) => {
			if (
				cancelMenuRef.current &&
				!cancelMenuRef.current.contains(event.target as Node)
			) {
				setConfirmCancelOpen(false);
			}
		};
		document.addEventListener("mousedown", handleClickOutside);
		return () => document.removeEventListener("mousedown", handleClickOutside);
	}, [confirmCancelOpen]);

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

	const handleConfirmCancel = () => {
		setConfirmCancelOpen(false);
		onCancel?.();
	};

	const borderTone = isError
		? "border-error/35 bg-error/10"
		: isCompleted
			? "border-success/35 bg-success/10"
			: isCancelled
				? "border-base-300 bg-base-200/80"
				: isPaused
					? "border-warning/35 bg-base-200"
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
					className={`relative rounded-2xl border p-3.5 text-base-content will-change-transform ${borderTone}`}
				>
					<div className="flex items-start justify-between gap-2.5">
						<div className="flex min-w-0 items-start gap-2.5">
							<div
								className={`mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-xl ${isError
									? "bg-error/15 text-error"
									: isCompleted
										? "bg-success/15 text-success"
										: isCancelled
											? "bg-base-300/80 text-base-content/65"
											: isPaused
												? "bg-warning/15 text-warning"
												: "bg-primary/15 text-primary"
									}`}
							>
								{isError ? (
									<AlertCircle className="h-4 w-4" />
								) : isCompleted ? (
									<CheckCircle2 className="h-4 w-4" />
								) : isCancelled ? (
									<Ban className="h-4 w-4" />
								) : isPaused ? (
									<Pause className="h-4 w-4" />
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
									{progressValue !== null && !isError && !isCancelled && (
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

						{/* Controles activos: Pausar/Reanudar + Cancelar con panel flotante encima */}
						{isActive && (canPauseResume || onCancel) && (
							<div className="flex shrink-0 items-center gap-1.5">
								{canPauseResume && (
									<m.button
										type="button"
										whileTap={{ scale: 0.94 }}
										onClick={isPaused ? onResume : onPause}
										aria-label={isPaused ? "Reanudar descarga" : "Pausar descarga"}
										title={isPaused ? "Reanudar descarga" : "Pausar descarga"}
										className={`inline-flex h-8 items-center gap-1 rounded-xl border px-2.5 text-xs font-semibold transition-colors ${isPaused
											? "border-primary/40 bg-primary/15 text-primary hover:bg-primary/20"
											: "border-base-300 bg-base-100/80 text-base-content/80 hover:border-primary/35 hover:text-base-content"
											}`}
									>
										{isPaused ? (
											<>
												<Play className="h-3.5 w-3.5 fill-current" />
												<span className="hidden sm:inline">Reanudar</span>
											</>
										) : (
											<>
												<Pause className="h-3.5 w-3.5" />
												<span className="hidden sm:inline">Pausar</span>
											</>
										)}
									</m.button>
								)}

								{onCancel && (
									<div ref={cancelMenuRef} className="relative">
										<m.button
											type="button"
											whileTap={{ scale: 0.94 }}
											aria-expanded={confirmCancelOpen}
											aria-haspopup="dialog"
											aria-label="Cancelar descarga"
											title="Cancelar descarga"
											onClick={() => setConfirmCancelOpen((prev) => !prev)}
											className={`inline-flex h-8 items-center gap-1 rounded-xl border px-2.5 text-xs font-semibold transition-colors ${confirmCancelOpen
												? "border-error/50 bg-error/20 text-error"
												: "border-error/25 bg-error/10 text-error hover:bg-error/18"
												}`}
										>
											<X className="h-3.5 w-3.5" />
											<span className="hidden sm:inline">Cancelar</span>
										</m.button>

										{/* Panel flotante encima para confirmar cancelación */}
										<AnimatePresence>
											{confirmCancelOpen && (
												<m.div
													role="dialog"
													aria-label="Confirmar cancelación de descarga"
													initial={{ opacity: 0, y: 6, scale: 0.96 }}
													animate={{ opacity: 1, y: 0, scale: 1 }}
													exit={{ opacity: 0, y: 4, scale: 0.96 }}
													transition={{ duration: 0.14, ease: "easeOut" }}
													className="surface-card absolute right-0 bottom-full z-30 mb-2 w-56 rounded-2xl p-3 shadow-lg will-change-transform"
												>
													<p className="text-xs font-bold text-base-content">
														¿Cancelar esta descarga?
													</p>
													<p className="mt-0.5 text-[11px] text-base-content/60">
														Se detendrá y se eliminará el archivo incompleto.
													</p>

													<div className="mt-2.5 flex items-center justify-end gap-1.5">
														<button
															type="button"
															onClick={() => setConfirmCancelOpen(false)}
															className="inline-flex h-8 items-center rounded-xl border border-base-300 bg-base-100 px-2.5 text-xs font-semibold text-base-content/80 transition-colors hover:text-base-content"
														>
															Seguir
														</button>
														<button
															type="button"
															onClick={handleConfirmCancel}
															className="inline-flex h-8 items-center gap-1 rounded-xl bg-error px-2.5 text-xs font-semibold text-error-content transition-opacity hover:opacity-90"
														>
															<Trash2 className="h-3.5 w-3.5" />
															<span>Eliminar</span>
														</button>
													</div>
												</m.div>
											)}
										</AnimatePresence>
									</div>
								)}
							</div>
						)}

						{(isError || isCompleted || isCancelled) && onDismiss && (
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
					{isActive && (
						<div className="mt-3 h-2 w-full overflow-hidden rounded-full bg-base-300/80">
							{progressValue !== null &&
								(state.totalBytes !== null ||
									(state.stage === "converting" && progressValue > 0)) ? (
								<m.div
									initial={{ scaleX: 0 }}
									animate={{ scaleX: Math.max(0.02, progressValue / 100) }}
									transition={{ duration: 0.18, ease: "easeOut" }}
									className={`h-full w-full origin-left rounded-full will-change-transform ${isPaused ? "bg-warning" : "bg-primary"
										}`}
								/>
							) : isPaused ? (
								<div className="h-full w-2/5 rounded-full bg-warning/75" />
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
						<div className="mt-2.5 space-y-2">
							<div className="flex items-center justify-between gap-2 rounded-xl bg-base-200/80 px-3 py-2 text-xs">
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

							{state.contentUri && (
								<div className="grid grid-cols-2 gap-2">
									<button
										type="button"
										onClick={() =>
											openAndroidFile(state.contentUri!, state.mimeType)
										}
										className="inline-flex h-9 items-center justify-center gap-1.5 rounded-xl border border-primary/35 bg-primary/12 px-3 text-xs font-semibold text-primary transition-colors hover:bg-primary/20"
									>
										<ExternalLink className="h-3.5 w-3.5" />
										<span>Abrir archivo</span>
									</button>
									<button
										type="button"
										onClick={() =>
											shareAndroidFile(
												state.contentUri!,
												state.mimeType,
												state.fileName,
											)
										}
										className="inline-flex h-9 items-center justify-center gap-1.5 rounded-xl border border-base-300 bg-base-100/85 px-3 text-xs font-semibold text-base-content/85 transition-colors hover:border-primary/40 hover:text-primary"
									>
										<Share2 className="h-3.5 w-3.5" />
										<span>Compartir</span>
									</button>
								</div>
							)}
						</div>
					)}
				</m.section>
			)}
		</AnimatePresence>
	);
}
