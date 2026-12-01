import {
	AlertCircle,
	CheckCircle2,
	Clock,
	ListOrdered,
	Loader2,
	Play,
	RotateCw,
	Sparkles,
	Trash2,
	X,
} from "lucide-react";
import type { QueueItem } from "./useDownloadQueue";

export interface DownloadQueuePanelProps<TPayload> {
	items: QueueItem<TPayload>[];
	isRunning: boolean;
	isBusy: boolean;
	pendingCount: number;
	completedCount: number;
	onStartQueue: () => void;
	onRemoveItem: (id: string) => void;
	onRetryItem: (id: string) => void;
	onClearCompleted: () => void;
	onClearAll: () => void;
}

export function DownloadQueuePanel<TPayload>({
	items,
	isRunning,
	isBusy,
	pendingCount,
	completedCount,
	onStartQueue,
	onRemoveItem,
	onRetryItem,
	onClearCompleted,
	onClearAll,
}: DownloadQueuePanelProps<TPayload>) {
	if (items.length === 0) {
		return null;
	}

	return (
		<div className="surface-card space-y-3 rounded-3xl p-4 sm:p-5">
			<div className="flex flex-wrap items-center justify-between gap-2">
				<div className="flex items-center gap-2">
					<span className="flex h-8 w-8 items-center justify-center rounded-xl bg-primary/12 text-primary">
						<ListOrdered className="h-4 w-4" />
					</span>
					<div>
						<h3 className="text-xs font-bold text-base-content sm:text-sm">
							Cola de descargas ({items.length})
						</h3>
						<p className="text-[11px] text-base-content/55">
							{pendingCount > 0
								? `${pendingCount} ${pendingCount === 1 ? "pendiente" : "pendientes"}`
								: "Sin pendientes"}
							{completedCount > 0
								? ` · ${completedCount} ${completedCount === 1 ? "completada" : "completadas"}`
								: ""}
						</p>
					</div>
				</div>

				<div className="flex flex-wrap items-center gap-1.5">
					{pendingCount > 0 && !isRunning && !isBusy && (
						<button
							type="button"
							onClick={onStartQueue}
							className="inline-flex h-8 items-center gap-1.5 rounded-xl bg-primary px-3 text-xs font-semibold text-primary-content shadow-sm transition-all hover:brightness-105"
						>
							<Play className="h-3.5 w-3.5" />
							<span>Iniciar cola</span>
						</button>
					)}

					{completedCount > 0 && (
						<button
							type="button"
							onClick={onClearCompleted}
							className="inline-flex h-8 items-center gap-1 rounded-xl border border-base-300/80 bg-base-100/70 px-2.5 text-[11px] font-semibold text-base-content/70 transition-colors hover:border-primary/40 hover:text-base-content"
						>
							<span>Limpiar listas</span>
						</button>
					)}

					<button
						type="button"
						onClick={onClearAll}
						title="Vaciar cola"
						aria-label="Vaciar cola"
						className="inline-flex h-8 items-center gap-1 rounded-xl border border-base-300/80 bg-base-100/70 px-2.5 text-[11px] font-semibold text-base-content/60 transition-colors hover:border-error/40 hover:text-error"
					>
						<Trash2 className="h-3.5 w-3.5" />
						<span className="hidden sm:inline">Vaciar</span>
					</button>
				</div>
			</div>

			<div className="space-y-2">
				{items.map((item) => {
					const isActive = item.status === "downloading";
					const canRetry =
						item.status === "error" || item.status === "cancelled";

					return (
						<div
							key={item.id}
							className={`flex items-center gap-3 rounded-2xl border p-2.5 transition-colors ${
								isActive
									? "border-primary/50 bg-primary/8"
									: item.status === "error"
										? "border-error/35 bg-error/5"
										: item.status === "completed"
											? "border-success/30 bg-success/5"
											: "border-base-300/70 bg-base-100/55"
							}`}
						>
							<div className="relative h-11 w-16 shrink-0 overflow-hidden rounded-lg bg-base-300">
								{item.thumbnailUrl ? (
									<img
										src={item.thumbnailUrl}
										alt={item.title}
										loading="lazy"
										referrerPolicy="no-referrer"
										className="h-full w-full object-cover"
									/>
								) : (
									<div className="flex h-full w-full items-center justify-center bg-primary/12 text-primary">
										<Sparkles className="h-4 w-4" />
									</div>
								)}
							</div>

							<div className="min-w-0 flex-1 space-y-0.5">
								<p
									title={item.title}
									className="truncate text-xs font-bold text-base-content"
								>
									{item.title}
								</p>
								<div className="flex flex-wrap items-center gap-1.5 text-[11px] text-base-content/60">
									<span className="rounded-md bg-primary/12 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-primary">
										{item.formatLabel}
									</span>
									{item.subtitle && (
										<span className="truncate">{item.subtitle}</span>
									)}
									{item.status === "pending" && (
										<span className="inline-flex items-center gap-1 text-base-content/55">
											<Clock className="h-3 w-3" />
											En espera
										</span>
									)}
									{item.status === "downloading" && (
										<span className="inline-flex items-center gap-1 font-semibold text-primary">
											<Loader2 className="h-3 w-3 animate-spin" />
											Descargando...
										</span>
									)}
									{item.status === "completed" && (
										<span className="inline-flex items-center gap-1 font-semibold text-success">
											<CheckCircle2 className="h-3 w-3" />
											Completado
										</span>
									)}
									{item.status === "cancelled" && (
										<span className="inline-flex items-center gap-1 font-semibold text-warning">
											Cancelado
										</span>
									)}
									{item.status === "error" && (
										<span
											title={item.error ?? undefined}
											className="inline-flex min-w-0 items-center gap-1 truncate font-semibold text-error"
										>
											<AlertCircle className="h-3 w-3 shrink-0" />
											<span className="truncate">
												{item.error ?? "Error"}
											</span>
										</span>
									)}
								</div>
							</div>

							<div className="flex shrink-0 items-center gap-1">
								{canRetry && !isBusy && (
									<button
										type="button"
										onClick={() => onRetryItem(item.id)}
										title="Reintentar descarga"
										aria-label="Reintentar descarga"
										className="flex h-7 w-7 items-center justify-center rounded-lg border border-base-300/80 bg-base-100/80 text-base-content/70 transition-colors hover:border-primary/40 hover:text-primary"
									>
										<RotateCw className="h-3.5 w-3.5" />
									</button>
								)}
								{!isActive && (
									<button
										type="button"
										onClick={() => onRemoveItem(item.id)}
										title="Quitar de la cola"
										aria-label="Quitar de la cola"
										className="flex h-7 w-7 items-center justify-center rounded-lg text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-error"
									>
										<X className="h-3.5 w-3.5" />
									</button>
								)}
							</div>
						</div>
					);
				})}
			</div>
		</div>
	);
}
