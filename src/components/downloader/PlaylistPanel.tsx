import { AlertTriangle, CheckSquare, Download, FolderDown, ListVideo, Loader2, Sparkles, Square, X, } from "lucide-react";
import { isAndroidRuntime, type PlaylistEntry, type PlaylistInfo } from "./types";
import { formatDuration } from "./useVideoMetadata";
import { useEffect, useState } from "react";

export interface PlaylistPanelProps {
	playlist: PlaylistInfo | null;
	isLoading: boolean;
	error: string | null;
	formatLabel: string;
	onDownloadSelected: (
		entries: PlaylistEntry[],
		playlistTitle: string,
	) => void;
	onDismiss?: () => void;
}

export function PlaylistPanel({ playlist, isLoading, error, formatLabel, onDownloadSelected, onDismiss, }: PlaylistPanelProps) {
	const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());

	useEffect(() => {
		if (playlist) {
			setSelectedIds(new Set(playlist.entries.map((entry) => entry.id)));
		} else {
			setSelectedIds(new Set());
		}
	}, [playlist]);

	if (!isLoading && !playlist && !error) {
		return null;
	}

	const totalCount = playlist?.entries.length ?? 0;
	const selectedCount = selectedIds.size;
	const allSelected = totalCount > 0 && selectedCount === totalCount;

	const toggleEntry = (id: string) => {
		setSelectedIds((prev) => {
			const next = new Set(prev);
			if (next.has(id)) {
				next.delete(id);
			} else {
				next.add(id);
			}
			return next;
		});
	};

	const toggleAll = () => {
		if (!playlist) return;
		if (allSelected) {
			setSelectedIds(new Set());
		} else {
			setSelectedIds(new Set(playlist.entries.map((e) => e.id)));
		}
	};

	const handleConfirmDownload = () => {
		if (!playlist || selectedCount === 0) return;
		const chosen = playlist.entries.filter((entry) =>
			selectedIds.has(entry.id),
		);
		onDownloadSelected(chosen, playlist.title);
	};

	return (
		<div className="surface-card space-y-3 rounded-2xl p-3.5 sm:p-4">
			<div className="flex items-start justify-between gap-2">
				<div className="flex min-w-0 items-center gap-2.5">
					<span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary/12 text-primary">
						{isLoading ? (
							<Loader2 className="h-4 w-4 animate-spin" />
						) : (
							<ListVideo className="h-4 w-4" />
						)}
					</span>
					<div className="min-w-0">
						<p className="truncate text-xs font-bold text-base-content sm:text-sm">
							{isLoading
								? "Leyendo playlist..."
								: playlist
									? playlist.title
									: "Error al leer playlist"}
						</p>
						<p className="truncate text-[11px] text-base-content/55">
							{isLoading
								? "Obteniendo lista de videos..."
								: playlist
									? isAndroidRuntime()
										? `${totalCount} ${totalCount === 1 ? "video" : "videos"} · Se descargarán en cola en Descargas`
										: `${totalCount} ${totalCount === 1 ? "video" : "videos"} · Se guardará en Descargas/${playlist.title}`
									: error}
						</p>
					</div>
				</div>

				{onDismiss && (
					<button
						type="button"
						onClick={onDismiss}
						title="Ocultar playlist"
						aria-label="Ocultar playlist"
						className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
					>
						<X className="h-4 w-4" />
					</button>
				)}
			</div>

			{error && !isLoading && (
				<p className="flex items-center gap-1.5 text-xs font-medium text-warning">
					<AlertTriangle className="h-3.5 w-3.5 shrink-0" />
					<span>{error}</span>
				</p>
			)}

			{playlist && !isLoading && (
				<>
					<div className="flex items-center justify-between gap-2">
						<button
							type="button"
							onClick={toggleAll}
							className="inline-flex items-center gap-1.5 rounded-lg px-2 py-1 text-[11px] font-semibold text-base-content/75 transition-colors hover:bg-base-300/60 hover:text-base-content"
						>
							{allSelected ? (
								<CheckSquare className="h-3.5 w-3.5 text-primary" />
							) : (
								<Square className="h-3.5 w-3.5" />
							)}
							<span>
								{allSelected ? "Deseleccionar todos" : "Seleccionar todos"}
							</span>
						</button>

						<span className="inline-flex items-center gap-1 text-[11px] font-medium text-base-content/55">
							<FolderDown className="h-3.5 w-3.5 text-primary" />
							<span>
								{selectedCount} de {totalCount} seleccionados
							</span>
						</span>
					</div>

					<div className="max-h-60 space-y-1.5 overflow-y-auto pr-1">
						{playlist.entries.map((entry, idx) => {
							const checked = selectedIds.has(entry.id);
							return (
								<label
									key={`${entry.id}_${idx}`}
									className={`flex cursor-pointer items-center gap-2.5 rounded-xl border p-2 transition-colors ${checked
											? "border-primary/40 bg-primary/8"
											: "border-base-300/60 bg-base-100/50 opacity-65 hover:opacity-100"
										}`}
								>
									<input
										type="checkbox"
										checked={checked}
										onChange={() => toggleEntry(entry.id)}
										className="checkbox checkbox-primary checkbox-xs shrink-0"
									/>

									<div className="relative h-9 w-14 shrink-0 overflow-hidden rounded-md bg-base-300">
										{entry.thumbnailUrl ? (
											<img
												src={entry.thumbnailUrl}
												alt={entry.title}
												loading="lazy"
												referrerPolicy="no-referrer"
												className="h-full w-full object-cover"
											/>
										) : (
											<div className="flex h-full w-full items-center justify-center bg-primary/12 text-primary">
												<Sparkles className="h-3.5 w-3.5" />
											</div>
										)}
									</div>

									<div className="min-w-0 flex-1">
										<p className="truncate text-xs font-semibold text-base-content">
											{idx + 1}. {entry.title}
										</p>
										<div className="flex items-center gap-2 text-[10px] text-base-content/55">
											{entry.channel && (
												<span className="truncate">{entry.channel}</span>
											)}
											{entry.durationSeconds != null && (
												<span className="shrink-0 font-mono">
													{formatDuration(entry.durationSeconds)}
												</span>
											)}
										</div>
									</div>
								</label>
							);
						})}
					</div>

					<button
						type="button"
						disabled={selectedCount === 0}
						onClick={handleConfirmDownload}
						className="flex h-11 w-full items-center justify-center gap-2 rounded-xl bg-primary px-4 text-xs font-bold text-primary-content shadow-sm transition-all hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-45 sm:text-sm"
					>
						<Download className="h-4 w-4" />
						<span>
							Descargar {selectedCount}{" "}
							{selectedCount === 1 ? "video" : "videos"} en {formatLabel}
						</span>
					</button>
				</>
			)}
		</div>
	);
}
