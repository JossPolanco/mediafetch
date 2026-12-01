import { buildDownloadOptionsPayload, buildFormatOptionsFromResolutions, hasDownloadOptionsErrors, INITIAL_DOWNLOAD_OPTIONS_STATE, isAndroidRuntime, parseTimestampToSeconds, resolveFormatOption, validateDownloadOptionsState, type DownloadFormat, type DownloadOptions, type DownloadOptionsFormState, type DownloadOptionsVisibility, type PlaylistEntry, type PlaylistInfo, } from "./types";
import { AlertTriangle, Check, ClipboardPaste, Clock, Download, Link2, ListPlus, Loader2, RefreshCw, Search, Sparkles, User, X, } from "lucide-react";
import { type FormEvent, type KeyboardEvent, useCallback, useEffect, useMemo, useState } from "react";
import { useYouTubeSearch, type YouTubeSearchItem } from "./useYouTubeSearch";
import { detectYouTubeInputMode, parseYouTubeUrl } from "./youtubeUtils";
import { formatDuration, useVideoMetadata } from "./useVideoMetadata";
import { YouTubeSearchResults } from "./YouTubeSearchResults";
import { DownloadOptionsPanel } from "./DownloadOptionsPanel";
import { DownloadQueuePanel } from "./DownloadQueuePanel";
import { useDownloadQueue } from "./useDownloadQueue";
import { DownloadStatus } from "./DownloadStatus";
import { FormatSelector } from "./FormatSelector";
import { PlaylistPanel } from "./PlaylistPanel";
import { useDownloader } from "./useDownloader";
import { invoke } from "@tauri-apps/api/core";
import { useLocation } from "react-router-dom";
import { m } from "motion/react";

const resolutionsCache = new Map<string, number[]>();

interface YouTubeQueuePayload {
	url: string;
	format: DownloadFormat;
	customFilename: string;
	options: DownloadOptions | null;
}

const KIND_LABELS = {
	video: "YouTube",
	shorts: "Shorts",
	music: "YouTube Music",
	live: "En vivo",
} as const;

export function DownloaderForm() {
	const location = useLocation();
	const [inputValue, setInputValue] = useState<string>("");
	const [selectedSearchVideo, setSelectedSearchVideo] =
		useState<YouTubeSearchItem | null>(null);
	const [customFilename, setCustomFilename] = useState<string>("");
	const [optionsState, setOptionsState] = useState<DownloadOptionsFormState>(
		INITIAL_DOWNLOAD_OPTIONS_STATE,
	);
	const [format, setFormat] = useState<DownloadFormat>("mp3");
	const [availableResolutions, setAvailableResolutions] = useState<
		number[] | null
	>(null);
	const [isLoadingResolutions, setIsLoadingResolutions] =
		useState<boolean>(false);
	const [playlistInfo, setPlaylistInfo] = useState<PlaylistInfo | null>(null);
	const [isLoadingPlaylist, setIsLoadingPlaylist] = useState<boolean>(false);
	const [playlistError, setPlaylistError] = useState<string | null>(null);
	const [dismissedPlaylistId, setDismissedPlaylistId] = useState<string | null>(
		null,
	);
	const [showOptions, setShowOptions] = useState<boolean>(false);
	const [justPasted, setJustPasted] = useState<boolean>(false);
	const [thumbFailed, setThumbFailed] = useState<boolean>(false);

	const {
		state,
		isBusy,
		startDownload,
		cancelDownload,
		pauseDownload,
		resumeDownload,
		resetStatus,
	} = useDownloader();

	const dynamicFormatOptions = useMemo(
		() => buildFormatOptionsFromResolutions(availableResolutions),
		[availableResolutions],
	);
	const selectedOption = resolveFormatOption(format, dynamicFormatOptions);
	const extensionPreview = selectedOption.extension;

	const inputMode = useMemo(() => detectYouTubeInputMode(inputValue), [inputValue]);
	const parsedUrl = useMemo(
		() => (inputMode === "url" ? parseYouTubeUrl(inputValue) : parseYouTubeUrl("")),
		[inputMode, inputValue],
	);

	const hasText = inputValue.trim().length > 0;
	const isSearchMode = inputMode === "search";
	const showInvalidUrlHint =
		inputMode === "url" && inputValue.trim().length > 8 && !parsedUrl.isValid;

	// Modo 1 (Enlace directo): obtiene metadatos del video exacto
	const { metadata, isLoading: isLoadingMetadata } = useVideoMetadata(
		parsedUrl.normalizedUrl ?? inputValue,
		inputMode === "url" && parsedUrl.isValid && !parsedUrl.isPlaylistOnly,
		parsedUrl.videoId,
	);

	// Modo 2 (Búsqueda por nombre): obtiene hasta 5 resultados
	const {
		results: searchResults,
		isSearching,
		searchError,
		hasSearched,
		searchNow,
	} = useYouTubeSearch(inputValue, isSearchMode);

	// URL activa lista para editar opciones y descargar
	const activeDownloadUrl = useMemo(() => {
		if (inputMode === "url" && parsedUrl.isValid && !parsedUrl.isPlaylistOnly) {
			return parsedUrl.normalizedUrl ?? inputValue.trim();
		}
		if (isSearchMode && selectedSearchVideo) {
			return selectedSearchVideo.url;
		}
		return null;
	}, [inputMode, parsedUrl, inputValue, isSearchMode, selectedSearchVideo]);

	const isAndroid = isAndroidRuntime();
	const hasSelectedVideo = activeDownloadUrl !== null;
	const hasActivePlaylist =
		inputMode === "url" &&
		parsedUrl.isValid &&
		parsedUrl.playlistId !== null &&
		dismissedPlaylistId !== parsedUrl.playlistId;
	const controlsDisabled = !hasSelectedVideo && !hasActivePlaylist;
	const downloadDisabled = isBusy || !hasSelectedVideo;

	// En PC, detecta resoluciones reales disponibles para el video activo
	useEffect(() => {
		if (isAndroid || !activeDownloadUrl) {
			setAvailableResolutions(null);
			setIsLoadingResolutions(false);
			return;
		}

		const cached = resolutionsCache.get(activeDownloadUrl);
		if (cached) {
			setAvailableResolutions(cached);
			setIsLoadingResolutions(false);
			return;
		}

		let cancelled = false;
		setAvailableResolutions(null);
		setIsLoadingResolutions(true);

		const timer = window.setTimeout(async () => {
			try {
				const heights = await invoke<number[]>("get_available_resolutions", {
					url: activeDownloadUrl,
				});
				if (!cancelled) {
					resolutionsCache.set(activeDownloadUrl, heights);
					setAvailableResolutions(heights);
				}
			} catch {
				if (!cancelled) {
					setAvailableResolutions(null);
				}
			} finally {
				if (!cancelled) {
					setIsLoadingResolutions(false);
				}
			}
		}, 450);

		return () => {
			cancelled = true;
			window.clearTimeout(timer);
		};
	}, [isAndroid, activeDownloadUrl]);

	// En PC, carga la lista de videos cuando el enlace incluye una playlist (?list=...)
	useEffect(() => {
		if (!hasActivePlaylist || !parsedUrl.normalizedUrl) {
			setPlaylistInfo(null);
			setIsLoadingPlaylist(false);
			setPlaylistError(null);
			return;
		}

		let cancelled = false;
		setPlaylistInfo(null);
		setPlaylistError(null);
		setIsLoadingPlaylist(true);

		const timer = window.setTimeout(async () => {
			try {
				const info = await invoke<PlaylistInfo>("get_playlist_info", {
					url: parsedUrl.normalizedUrl,
				});
				if (!cancelled) {
					setPlaylistInfo(info);
				}
			} catch (err: unknown) {
				if (!cancelled) {
					const msg =
						typeof err === "string"
							? err
							: err instanceof Error
								? err.message
								: "No se pudo leer la playlist.";
					setPlaylistError(msg);
				}
			} finally {
				if (!cancelled) {
					setIsLoadingPlaylist(false);
				}
			}
		}, 350);

		return () => {
			cancelled = true;
			window.clearTimeout(timer);
		};
	}, [hasActivePlaylist, parsedUrl.normalizedUrl]);

	const runQueuedYouTubeItem = useCallback(
		(payload: YouTubeQueuePayload) =>
			startDownload(
				payload.url,
				payload.format,
				payload.customFilename,
				payload.options,
			),
		[startDownload],
	);

	const queue = useDownloadQueue<YouTubeQueuePayload>(
		runQueuedYouTubeItem,
		isBusy,
	);

	useEffect(() => {
		const routeState = location.state as {
			sharedUrl?: string;
			sharedAt?: number;
		} | null;
		if (routeState?.sharedUrl) {
			setInputValue(routeState.sharedUrl);
			setSelectedSearchVideo(null);
			setDismissedPlaylistId(null);
		}
	}, [location.state]);

	useEffect(() => {
		setThumbFailed(false);
		setOptionsState((prev) =>
			prev.customCoverDataUrl || prev.customCoverName
				? { ...prev, customCoverDataUrl: null, customCoverName: null }
				: prev,
		);
	}, [parsedUrl.videoId, selectedSearchVideo?.videoId]);

	useEffect(() => {
		if (!hasSelectedVideo) {
			setShowOptions(false);
		}
	}, [hasSelectedVideo]);

	const handleInputChange = (nextValue: string) => {
		setInputValue(nextValue);
		if (selectedSearchVideo) {
			setSelectedSearchVideo(null);
		}
	};

	const handleClearInput = () => {
		setInputValue("");
		setSelectedSearchVideo(null);
	};

	const handleInputKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
		if (event.key === "Enter" && isSearchMode && !selectedSearchVideo) {
			event.preventDefault();
			searchNow();
		}
	};

	const optionsVisibility: DownloadOptionsVisibility = {
		showMetadata: !isAndroid || format === "mp3",
		showEmbedThumbnail: format === "mp3",
		showTrim: true,
		showAudioQuality: format === "mp3",
		showAudioLanguage: true,
		showRapidApiFlags: isAndroid,
	};

	const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
		event.preventDefault();
		if (!activeDownloadUrl) {
			if (isSearchMode) {
				searchNow();
			}
			return;
		}
		const optionErrors = validateDownloadOptionsState(
			optionsState,
			optionsVisibility,
		);
		if (hasDownloadOptionsErrors(optionErrors)) {
			setShowOptions(true);
			return;
		}
		const payloadOptions = buildDownloadOptionsPayload(
			optionsState,
			optionsVisibility,
			activeCard?.thumbnailUrl,
		);
		await startDownload(
			activeDownloadUrl,
			format,
			customFilename,
			payloadOptions,
		);
	};

	const handleAddToQueue = () => {
		if (!activeDownloadUrl) return;
		const optionErrors = validateDownloadOptionsState(
			optionsState,
			optionsVisibility,
		);
		if (hasDownloadOptionsErrors(optionErrors)) {
			setShowOptions(true);
			return;
		}
		const payloadOptions = buildDownloadOptionsPayload(
			optionsState,
			optionsVisibility,
			activeCard?.thumbnailUrl,
		);
		queue.enqueue({
			title:
				customFilename.trim() ||
				activeCard?.title ||
				activeDownloadUrl,
			subtitle: activeCard?.channel ?? undefined,
			thumbnailUrl: activeCard?.thumbnailUrl ?? null,
			formatLabel: selectedOption.shortLabel,
			payload: {
				url: activeDownloadUrl,
				format,
				customFilename,
				options: payloadOptions,
			},
		});
		setInputValue("");
		setSelectedSearchVideo(null);
		setCustomFilename("");
		setOptionsState({ ...INITIAL_DOWNLOAD_OPTIONS_STATE });
		setShowOptions(false);
	};

	const handleDownloadPlaylistSelected = (
		entries: PlaylistEntry[],
		playlistTitle: string,
	) => {
		const baseOptions =
			buildDownloadOptionsPayload(optionsState, optionsVisibility) ?? {};

		for (const entry of entries) {
			const itemOptions: DownloadOptions = {
				...baseOptions,
				...(isAndroid ? {} : { subfolder: playlistTitle }),
				...(format === "mp3" && entry.thumbnailUrl
					? {
							embedThumbnail: true,
							thumbnailUrl:
								optionsState.customCoverDataUrl ?? entry.thumbnailUrl,
						}
					: {}),
			};
			queue.enqueue({
				title: entry.title,
				subtitle: entry.channel ?? playlistTitle,
				thumbnailUrl: entry.thumbnailUrl,
				formatLabel: selectedOption.shortLabel,
				payload: {
					url: entry.url,
					format,
					customFilename: "",
					options: itemOptions,
				},
			});
		}

		queue.startQueue();
		setInputValue("");
		setSelectedSearchVideo(null);
		setPlaylistInfo(null);
		setDismissedPlaylistId(null);
	};

	const handlePasteUrl = async () => {
		try {
			const clipboardText = await navigator.clipboard.readText();
			if (clipboardText.trim()) {
				setInputValue(clipboardText.trim());
				setSelectedSearchVideo(null);
				setJustPasted(true);
				window.setTimeout(() => setJustPasted(false), 1500);
			}
		} catch {
			// Algunos WebViews restringen lectura automática del portapapeles
		}
	};

	const handleSelectSearchVideo = (item: YouTubeSearchItem) => {
		setSelectedSearchVideo(item);
	};

	// Tarjeta única de video seleccionado (tanto por enlace directo como por selección en búsqueda)
	const activeCard = useMemo(() => {
		if (inputMode === "url" && parsedUrl.isValid && !parsedUrl.isPlaylistOnly) {
			return {
				fromSearch: false,
				thumbnailUrl: parsedUrl.thumbnailUrl ?? metadata?.thumbnailUrl ?? null,
				title: metadata?.title ?? null,
				channel: metadata?.channel ?? null,
				durationSeconds: metadata?.durationSeconds ?? null,
				durationText:
					metadata?.durationSeconds != null
						? formatDuration(metadata.durationSeconds)
						: null,
				kind: parsedUrl.kind,
				isLoading: isLoadingMetadata,
			};
		}

		if (isSearchMode && selectedSearchVideo) {
			const parsedSecs = selectedSearchVideo.durationText
				? parseTimestampToSeconds(selectedSearchVideo.durationText)
				: null;
			return {
				fromSearch: true,
				thumbnailUrl: selectedSearchVideo.thumbnailUrl,
				title: selectedSearchVideo.title,
				channel: selectedSearchVideo.channel,
				durationSeconds: parsedSecs != null ? Math.round(parsedSecs) : null,
				durationText: selectedSearchVideo.durationText,
				kind: "video" as const,
				isLoading: false,
			};
		}

		return null;
	}, [inputMode, parsedUrl, metadata, isLoadingMetadata, isSearchMode, selectedSearchVideo]);

	const showSearchResultsBox =
		isSearchMode &&
		!selectedSearchVideo &&
		(isSearching || searchResults.length > 0 || searchError !== null || hasSearched);

	const showSearchButton = isSearchMode && !selectedSearchVideo;

	return (
		<m.form
			onSubmit={handleSubmit}
			noValidate
			initial={{ opacity: 0, y: 8 }}
			animate={{ opacity: 1, y: 0 }}
			transition={{ duration: 0.2, ease: "easeOut" }}
			className="w-full space-y-3.5 will-change-transform"
		>
			{/* 1. Hero Dual Command Bar (URL o Búsqueda por nombre) */}
			<div>
				<div
					className={`surface-card group flex h-14 items-center gap-2 rounded-2xl px-3.5 transition-colors focus-within:border-primary ${showInvalidUrlHint
						? "border-warning/75"
						: hasSelectedVideo
							? "border-primary/50"
							: ""
						}`}
				>
					{isSearchMode ? (
						<Search
							className={`h-5 w-5 shrink-0 transition-colors ${selectedSearchVideo
								? "text-primary"
								: "text-base-content/50 group-focus-within:text-primary"
								}`}
						/>
					) : (
						<Link2
							className={`h-5 w-5 shrink-0 transition-colors ${parsedUrl.isValid
								? "text-primary"
								: "text-base-content/45 group-focus-within:text-primary"
								}`}
						/>
					)}

					<input
						id="youtube-url"
						type="text"
						inputMode="search"
						autoComplete="off"
						aria-label="Enlace de YouTube o nombre del video"
						placeholder="Pega un enlace o busca un video..."
						value={inputValue}
						onChange={(e) => handleInputChange(e.target.value)}
						onKeyDown={handleInputKeyDown}
						className="h-full w-full min-w-0 bg-transparent text-sm font-medium text-base-content placeholder:font-normal placeholder:text-base-content/45 focus:outline-none disabled:cursor-not-allowed sm:text-[15px]"
					/>

					{hasText && (
						<button
							type="button"
							onClick={handleClearInput}
							aria-label="Limpiar entrada"
							className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
						>
							<X className="h-4 w-4" />
						</button>
					)}

					{showSearchButton ? (
						<m.button
							type="button"
							whileTap={{ scale: 0.96 }}
							onClick={searchNow}
							disabled={inputValue.trim().length < 2}
							aria-label="Buscar en YouTube"
							className="inline-flex h-9 shrink-0 items-center gap-1.5 rounded-xl bg-primary/12 px-3 text-xs font-semibold text-primary transition-colors hover:bg-primary/20 disabled:cursor-not-allowed disabled:opacity-50"
						>
							{isSearching ? (
								<Loader2 className="h-3.5 w-3.5 animate-spin" />
							) : (
								<Search className="h-3.5 w-3.5" />
							)}
							<span>Buscar</span>
						</m.button>
					) : (
						<m.button
							type="button"
							whileTap={{ scale: 0.96 }}
							onClick={handlePasteUrl}
							aria-label="Pegar enlace"
							className={`inline-flex h-9 shrink-0 items-center gap-1.5 rounded-xl px-3 text-xs font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${justPasted
								? "bg-success/15 text-success"
								: "bg-base-100 text-base-content/80 hover:bg-primary/12 hover:text-primary"
								}`}
						>
							{justPasted ? (
								<>
									<Check className="h-3.5 w-3.5" />
									<span>Pegado</span>
								</>
							) : (
								<>
									<ClipboardPaste className="h-3.5 w-3.5" />
									<span>Pegar</span>
								</>
							)}
						</m.button>
					)}
				</div>

				{/* 1A. Lista de resultados de búsqueda (máx. 5 tarjetas seleccionables) */}
				<div
					className={`grid transition-[grid-template-rows,opacity,margin] duration-200 ease-out ${showSearchResultsBox
						? "mt-2.5 grid-rows-[1fr] opacity-100"
						: "mt-0 grid-rows-[0fr] opacity-0"
						}`}
				>
					<div className="overflow-hidden">
						{showSearchResultsBox && (
							<YouTubeSearchResults
								results={searchResults}
								isSearching={isSearching}
								searchError={searchError}
								hasSearched={hasSearched}
								disabled={isBusy}
								onSelect={handleSelectSearchVideo}
							/>
						)}
					</div>
				</div>

				{/* 1B. Tarjeta del video exacto (por URL directa o elegido de los resultados) */}
				<div
					className={`grid transition-[grid-template-rows,opacity,margin] duration-200 ease-out ${activeCard !== null
						? "mt-2.5 grid-rows-[1fr] opacity-100"
						: "mt-0 grid-rows-[0fr] opacity-0"
						}`}
				>
					<div className="overflow-hidden">
						{activeCard && (
							<div className="surface-card flex items-center gap-3 rounded-2xl p-2.5">
								<div className="relative h-16 w-28 shrink-0 overflow-hidden rounded-xl bg-base-300">
									{activeCard.thumbnailUrl && !thumbFailed ? (
										<img
											src={activeCard.thumbnailUrl}
											alt={activeCard.title ?? "Miniatura del video"}
											loading="lazy"
											decoding="async"
											onError={() => setThumbFailed(true)}
											className="h-full w-full object-cover"
										/>
									) : (
										<div className="flex h-full w-full items-center justify-center bg-primary/12 text-primary">
											<Sparkles className="h-5 w-5" />
										</div>
									)}

									{activeCard.durationText && (
										<span className="absolute right-1.5 bottom-1.5 rounded-md bg-black/80 px-1.5 py-0.5 font-mono text-[10px] font-semibold leading-none text-white">
											{activeCard.durationText}
										</span>
									)}
								</div>

								<div className="min-w-0 flex-1 space-y-1">
									{activeCard.isLoading ? (
										<div
											className="space-y-2 py-1"
											aria-label="Cargando información del video"
										>
											<div className="h-3.5 w-4/5 animate-pulse rounded-md bg-base-300" />
											<div className="h-3 w-2/5 animate-pulse rounded-md bg-base-300/80" />
										</div>
									) : activeCard.title ? (
										<>
											<p
												title={activeCard.title}
												className="line-clamp-2 text-[13px] font-bold leading-snug text-base-content"
											>
												{activeCard.title}
											</p>
											<div className="flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-xs text-base-content/60">
												{activeCard.channel && (
													<span className="inline-flex min-w-0 items-center gap-1 truncate">
														<User className="h-3 w-3 shrink-0 opacity-75" />
														<span className="truncate">{activeCard.channel}</span>
													</span>
												)}
												{activeCard.durationText && (
													<span className="inline-flex shrink-0 items-center gap-1 font-mono text-[11px] sm:hidden">
														<Clock className="h-3 w-3 opacity-75" />
														{activeCard.durationText}
													</span>
												)}
												{activeCard.kind !== "video" && (
													<span className="rounded-md bg-primary/12 px-1.5 py-0.5 text-[10px] font-semibold text-primary">
														{KIND_LABELS[activeCard.kind]}
													</span>
												)}
											</div>
										</>
									) : (
										<div className="flex items-center justify-between gap-2">
											<span className="truncate text-xs font-semibold text-base-content">
												{KIND_LABELS[activeCard.kind]}
											</span>
											<span className="inline-flex shrink-0 items-center gap-1 rounded-full bg-success/12 px-2 py-0.5 text-[11px] font-semibold text-success">
												<span className="h-1.5 w-1.5 rounded-full bg-success" />
												Listo
											</span>
										</div>
									)}
								</div>

								{activeCard.fromSearch && !isBusy && (
									<button
										type="button"
										onClick={() => setSelectedSearchVideo(null)}
										title="Elegir otro video de los resultados"
										aria-label="Cambiar video seleccionado"
										className="inline-flex h-8 shrink-0 items-center gap-1 rounded-xl border border-base-300/80 bg-base-100/80 px-2.5 text-[11px] font-semibold text-base-content/75 transition-colors hover:border-primary/40 hover:text-primary"
									>
										<RefreshCw className="h-3 w-3" />
										<span className="hidden sm:inline">Cambiar</span>
									</button>
								)}
							</div>
						)}
					</div>
				</div>

				{/* 1C. Panel de Playlist detectada (solo PC) */}
				{hasActivePlaylist && (
					<div className="mt-2.5">
						<PlaylistPanel
							playlist={playlistInfo}
							isLoading={isLoadingPlaylist}
							error={playlistError}
							formatLabel={selectedOption.shortLabel}
							onDownloadSelected={handleDownloadPlaylistSelected}
							onDismiss={
								parsedUrl.isPlaylistOnly
									? undefined
									: () => setDismissedPlaylistId(parsedUrl.playlistId)
							}
						/>
					</div>
				)}

				{/* Aviso suave si parece enlace pero no es de YouTube */}
				<div
					className={`grid transition-[grid-template-rows,opacity,margin] duration-150 ease-out ${showInvalidUrlHint
						? "mt-2 grid-rows-[1fr] opacity-100"
						: "mt-0 grid-rows-[0fr] opacity-0"
						}`}
				>
					<div className="overflow-hidden">
						<p className="flex items-center gap-1.5 px-1 text-xs font-medium text-warning">
							<AlertTriangle className="h-3.5 w-3.5 shrink-0" />
							Enlace no reconocido de YouTube
						</p>
					</div>
				</div>
			</div>

			{/* 2. Format + Scalable Options + Primary CTA */}
			<div
				className={`surface-card space-y-3.5 rounded-3xl p-4 transition-opacity duration-150 sm:p-5 ${!hasSelectedVideo && isSearchMode ? "opacity-65" : "opacity-100"
					}`}
			>
				<FormatSelector
					value={format}
					disabled={controlsDisabled}
					availableResolutions={isAndroid ? null : availableResolutions}
					isLoadingResolutions={!isAndroid && isLoadingResolutions}
					onChange={setFormat}
				/>

				<DownloadOptionsPanel
					idPrefix="youtube"
					isOpen={showOptions}
					disabled={controlsDisabled}
					extensionPreview={extensionPreview}
					customFilename={customFilename}
					defaultThumbnailUrl={activeCard?.thumbnailUrl ?? null}
					defaultMetadata={
						activeCard
							? {
								title: activeCard.title,
								artist: activeCard.channel,
							}
							: null
					}
					mediaDurationSeconds={activeCard?.durationSeconds ?? null}
					options={optionsState}
					showMetadata={optionsVisibility.showMetadata}
					showEmbedThumbnail={optionsVisibility.showEmbedThumbnail}
					showTrim={optionsVisibility.showTrim}
					showAudioQuality={optionsVisibility.showAudioQuality}
					showAudioLanguage={optionsVisibility.showAudioLanguage}
					showRapidApiFlags={optionsVisibility.showRapidApiFlags}
					onToggleOpen={() => setShowOptions((prev) => !prev)}
					onCustomFilenameChange={setCustomFilename}
					onOptionsChange={setOptionsState}
				/>

				{/* Primary CTA + Queue button */}
				<div className="flex items-center gap-2">
					<m.button
						type="submit"
						disabled={downloadDisabled}
						whileTap={downloadDisabled ? undefined : { scale: 0.985 }}
						transition={{ duration: 0.12 }}
						className={`flex h-13 flex-1 items-center justify-center gap-2 rounded-2xl px-5 text-sm font-bold transition-all sm:text-[15px] ${isBusy
							? "cursor-wait bg-primary/85 text-primary-content"
							: hasSelectedVideo
								? "cursor-pointer bg-primary text-primary-content shadow-md shadow-primary/25 hover:brightness-105"
								: "cursor-not-allowed border border-base-300/90 bg-base-100/70 text-base-content/40"
							}`}
					>
						{isBusy ? (
							<>
								<Loader2 className="h-4.5 w-4.5 animate-spin" />
								<span>Descargando...</span>
							</>
						) : !hasSelectedVideo && isSearchMode ? (
							<>
								<Search className="h-4.5 w-4.5" />
								<span>Selecciona un video</span>
							</>
						) : (
							<>
								<Download className="h-4.5 w-4.5" />
								<span>Descargar {selectedOption.shortLabel}</span>
							</>
						)}
					</m.button>

					<m.button
						type="button"
						disabled={!hasSelectedVideo}
						whileTap={!hasSelectedVideo ? undefined : { scale: 0.97 }}
						onClick={handleAddToQueue}
						title="Añadir a la cola de descargas"
						aria-label="Añadir a la cola de descargas"
						className="inline-flex h-13 shrink-0 items-center justify-center gap-1.5 rounded-2xl border border-base-300/90 bg-base-100/80 px-3.5 text-xs font-bold text-base-content/85 transition-colors hover:border-primary/50 hover:text-primary disabled:cursor-not-allowed disabled:opacity-45 sm:px-4 sm:text-sm"
					>
						<ListPlus className="h-4.5 w-4.5" />
						<span className="hidden sm:inline">Cola</span>
					</m.button>
				</div>
			</div>

			{/* 3. Live Status & Progress */}
			<DownloadStatus
				state={state}
				onDismiss={resetStatus}
				onCancel={cancelDownload}
				onPause={pauseDownload}
				onResume={resumeDownload}
			/>

			{/* 4. Download Queue */}
			<DownloadQueuePanel
				items={queue.items}
				isRunning={queue.isRunning}
				isBusy={isBusy}
				pendingCount={queue.pendingCount}
				completedCount={queue.completedCount}
				onStartQueue={queue.startQueue}
				onRemoveItem={queue.removeItem}
				onRetryItem={queue.retryItem}
				onClearCompleted={queue.clearCompleted}
				onClearAll={queue.clearAll}
			/>
		</m.form>
	);
}
