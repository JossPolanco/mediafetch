import type { YouTubeSearchItem } from "./useYouTubeSearch";
import { Search, User } from "lucide-react";
import { m } from "motion/react";

interface YouTubeSearchResultsProps {
	results: YouTubeSearchItem[];
	isSearching: boolean;
	searchError: string | null;
	hasSearched: boolean;
	disabled?: boolean;
	onSelect: (item: YouTubeSearchItem) => void;
}

export function YouTubeSearchResults({ results, isSearching, searchError, hasSearched, disabled = false, onSelect, }: YouTubeSearchResultsProps) {
	return (
		<div className="surface-card space-y-2 rounded-2xl p-2.5">
			<div className="flex items-center justify-between gap-2 px-1">
				<span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-base-content/70">
					<Search className="h-3.5 w-3.5 text-primary" />
					{isSearching
						? "Buscando en YouTube..."
						: results.length > 0
							? `Resultados (${results.length})`
							: "Búsqueda"}
				</span>

				{!isSearching && results.length > 0 && (
					<span className="text-[11px] font-medium text-base-content/45">
						Toca uno para elegir
					</span>
				)}
			</div>

			{isSearching ? (
				<div className="space-y-2" aria-label="Buscando videos">
					{[0, 1, 2].map((idx) => (
						<div
							key={idx}
							className="flex items-center gap-3 rounded-xl border border-base-300/60 bg-base-100/45 p-2"
						>
							<div className="h-13 w-23 shrink-0 animate-pulse rounded-lg bg-base-300" />
							<div className="min-w-0 flex-1 space-y-2">
								<div className="h-3.5 w-4/5 animate-pulse rounded-md bg-base-300" />
								<div className="h-3 w-2/5 animate-pulse rounded-md bg-base-300/80" />
							</div>
						</div>
					))}
				</div>
			) : searchError ? (
				<p className="px-1.5 py-2 text-xs font-medium text-warning">
					{searchError}
				</p>
			) : results.length > 0 ? (
				<div className="space-y-1.5" role="listbox" aria-label="Videos encontrados">
					{results.map((item) => (
						<m.button
							key={item.videoId}
							type="button"
							role="option"
							aria-selected={false}
							disabled={disabled}
							whileTap={disabled ? undefined : { scale: 0.988 }}
							transition={{ duration: 0.1 }}
							onClick={() => onSelect(item)}
							className="group flex w-full items-center gap-3 rounded-xl border border-base-300/70 bg-base-100/55 p-2 text-left transition-colors hover:border-primary/45 hover:bg-base-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary disabled:cursor-not-allowed disabled:opacity-50"
						>
							<div className="relative h-13 w-23 shrink-0 overflow-hidden rounded-lg bg-base-300">
								<img
									src={item.thumbnailUrl}
									alt={item.title}
									loading="lazy"
									decoding="async"
									className="h-full w-full object-cover"
								/>
								{item.durationText && (
									<span className="absolute right-1 bottom-1 rounded bg-black/80 px-1 py-0.5 font-mono text-[10px] font-semibold leading-none text-white">
										{item.durationText}
									</span>
								)}
							</div>

							<div className="min-w-0 flex-1 space-y-1">
								<p className="line-clamp-2 text-[13px] font-bold leading-snug text-base-content group-hover:text-primary">
									{item.title}
								</p>
								{item.channel && (
									<p className="inline-flex max-w-full items-center gap-1 truncate text-xs text-base-content/60">
										<User className="h-3 w-3 shrink-0 opacity-75" />
										<span className="truncate">{item.channel}</span>
									</p>
								)}
							</div>
						</m.button>
					))}
				</div>
			) : hasSearched ? (
				<p className="px-1.5 py-2 text-xs text-base-content/55">
					No se encontraron videos para esa búsqueda.
				</p>
			) : null}
		</div>
	);
}
