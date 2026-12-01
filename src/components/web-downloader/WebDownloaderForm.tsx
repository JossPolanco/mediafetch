import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, Check, ClipboardPaste, Clock, Download, Globe, Info, Link2, ListPlus, Loader2, Smartphone, User, X, } from "lucide-react";
import { useWebDownloader, useWebMediaInfo, type WebMediaInfo } from "./useWebDownloader";
import { type FormEvent, useCallback, useEffect, useMemo, useState } from "react";
import { useLocation } from "react-router-dom";
import { parseWebUrl, SUPPORTED_PLATFORMS_LABEL } from "./webUtils";
import {
	buildDownloadOptionsPayload,
	buildFormatOptionsFromResolutions,
	DownloadOptionsPanel,
	DownloadQueuePanel,
	DownloadStatus,
	FormatSelector,
	formatDuration,
	hasDownloadOptionsErrors,
	INITIAL_DOWNLOAD_OPTIONS_STATE,
	isAndroidRuntime,
	PlaylistPanel,
	resolveFormatOption,
	useDownloadQueue,
	validateDownloadOptionsState,
	type DownloadFormat,
	type DownloadOptions,
	type DownloadOptionsFormState,
	type DownloadOptionsVisibility,
	type PlaylistEntry,
	type PlaylistInfo,
} from "../downloader";
import { m } from "motion/react";

function extractPlaylistIdFromWebUrl(rawUrl: string): {
	playlistId: string | null;
	isPlaylistOnly: boolean;
} {
	try {
		const parsed = new URL(rawUrl.trim());
		const listId = parsed.searchParams.get("list")?.trim() || null;
		if (!listId) {
			return { playlistId: null, isPlaylistOnly: false };
		}
		const hasVideoParam = Boolean(parsed.searchParams.get("v")?.trim());
		const isPlaylistPath = parsed.pathname.toLowerCase().includes("playlist");
		return {
			playlistId: listId,
			isPlaylistOnly: isPlaylistPath || !hasVideoParam,
		};
	} catch {
		return { playlistId: null, isPlaylistOnly: false };
	}
}

interface WebQueuePayload {
	url: string;
	mediaInfo: WebMediaInfo | null;
	customFilename: string;
	options: DownloadOptions | null;
	format: DownloadFormat | null;
}

export function WebDownloaderForm() {
	const location = useLocation();
	const [url, setUrl] = useState<string>("");
	const [format, setFormat] = useState<DownloadFormat>("1080");
	const [customFilename, setCustomFilename] = useState<string>("");
	const [optionsState, setOptionsState] = useState<DownloadOptionsFormState>(
		INITIAL_DOWNLOAD_OPTIONS_STATE,
	);
	const [showOptions, setShowOptions] = useState<boolean>(false);
	const [justPasted, setJustPasted] = useState<boolean>(false);
	const [thumbFailed, setThumbFailed] = useState<boolean>(false);
	const [playlistInfo, setPlaylistInfo] = useState<PlaylistInfo | null>(null);
	const [isLoadingPlaylist, setIsLoadingPlaylist] = useState<boolean>(false);
	const [playlistError, setPlaylistError] = useState<string | null>(null);
	const [dismissedPlaylistId, setDismissedPlaylistId] = useState<string | null>(
		null,
	);

	const {
		state,
		isBusy,
		startDownload,
		cancelDownload,
		pauseDownload,
		resumeDownload,
		resetStatus,
	} = useWebDownloader();

	const parsedUrl = useMemo(() => parseWebUrl(url), [url]);
	const hasText = url.trim().length > 0;
	const showInvalidHint = hasText && url.trim().length > 8 && !parsedUrl.isValid;

	const isAndroid = isAndroidRuntime();
	const playlistMeta = useMemo(() => extractPlaylistIdFromWebUrl(url), [url]);
	const hasActivePlaylist =
		parsedUrl.isValid &&
		playlistMeta.playlistId !== null &&
		dismissedPlaylistId !== playlistMeta.playlistId;

	// En escritorio (yt-dlp) previsualizamos cualquier URL válida (excepto playlists puras); en Android solo plataformas RapidAPI
	const shouldFetchPreview =
		parsedUrl.isValid &&
		!playlistMeta.isPlaylistOnly &&
		(!isAndroid || parsedUrl.isSupportedPlatform);

	const {
		info: mediaInfo,
		isLoading: isLoadingInfo,
		fetchError,
	} = useWebMediaInfo(url, shouldFetchPreview);

	useEffect(() => {
		if (!hasActivePlaylist) {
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
					url: url.trim(),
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
	}, [hasActivePlaylist, url]);

	const dynamicFormatOptions = useMemo(
		() =>
			buildFormatOptionsFromResolutions(
				isAndroid ? null : mediaInfo?.availableResolutions,
			),
		[isAndroid, mediaInfo?.availableResolutions],
	);
	const selectedFormatOption = resolveFormatOption(
		format,
		dynamicFormatOptions,
	);

	const optionsVisibility: DownloadOptionsVisibility = {
		showMetadata: !isAndroid,
		showEmbedThumbnail: !isAndroid && format === "mp3",
		showTrim: !isAndroid,
		showAudioQuality: !isAndroid && format === "mp3",
		showAudioLanguage: !isAndroid,
		showRapidApiFlags: false,
	};

	useEffect(() => {
		const routeState = location.state as {
			sharedUrl?: string;
			sharedAt?: number;
		} | null;
		if (routeState?.sharedUrl) {
			setUrl(routeState.sharedUrl);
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
	}, [mediaInfo?.thumbnailUrl, url]);

	const runQueuedWebItem = useCallback(
		(payload: WebQueuePayload) =>
			startDownload(
				payload.url,
				payload.mediaInfo,
				payload.customFilename,
				payload.options,
				payload.format,
			),
		[startDownload],
	);

	const queue = useDownloadQueue<WebQueuePayload>(runQueuedWebItem, isBusy);

	const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
		event.preventDefault();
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
			mediaInfo?.thumbnailUrl,
		);
		await startDownload(
			url,
			mediaInfo,
			customFilename,
			payloadOptions,
			isAndroid ? null : format,
		);
	};

	const handleAddToQueue = () => {
		if (!parsedUrl.isValid) return;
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
			mediaInfo?.thumbnailUrl,
		);
		queue.enqueue({
			title: customFilename.trim() || mediaInfo?.title || url.trim(),
			subtitle: mediaInfo?.platform ?? parsedUrl.platform,
			thumbnailUrl: mediaInfo?.thumbnailUrl ?? null,
			formatLabel: isAndroid
				? (mediaInfo?.extension ?? "mp4").toUpperCase()
				: selectedFormatOption.shortLabel,
			payload: {
				url: url.trim(),
				mediaInfo,
				customFilename,
				options: payloadOptions,
				format: isAndroid ? null : format,
			},
		});
		setUrl("");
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
				formatLabel: isAndroid
					? "MP4"
					: selectedFormatOption.shortLabel,
				payload: {
					url: entry.url,
					mediaInfo: null,
					customFilename: "",
					options: itemOptions,
					format: isAndroid ? null : format,
				},
			});
		}

		queue.startQueue();
		setUrl("");
		setPlaylistInfo(null);
		setDismissedPlaylistId(null);
	};

	const handlePasteUrl = async () => {
		try {
			const clipboardText = await navigator.clipboard.readText();
			if (clipboardText.trim()) {
				setUrl(clipboardText.trim());
				setJustPasted(true);
				window.setTimeout(() => setJustPasted(false), 1500);
			}
		} catch {
			// Algunos WebViews restringen lectura automática del portapapeles
		}
	};

	const extensionPreview = isAndroid
		? `.${mediaInfo?.extension ?? "mp4"}`
		: selectedFormatOption.extension;
	const formattedDuration =
		mediaInfo?.durationSeconds != null
			? formatDuration(mediaInfo.durationSeconds)
			: null;

	const showPreviewBox =
		parsedUrl.isValid && (isLoadingInfo || mediaInfo !== null || fetchError !== null);

	return (
		<m.form
			onSubmit={handleSubmit}
			noValidate
			initial={{ opacity: 0, y: 8 }}
			animate={{ opacity: 1, y: 0 }}
			transition={{ duration: 0.2, ease: "easeOut" }}
			className="w-full space-y-3.5 will-change-transform"
		>
			{/* 1. URL Command Bar */}
			<div>
				<div
					className={`surface-card group flex h-14 items-center gap-2 rounded-2xl px-3.5 transition-colors focus-within:border-primary ${showInvalidHint
							? "border-warning/75"
							: parsedUrl.isValid
								? "border-primary/50"
								: ""
						}`}
				>
					<Link2
						className={`h-5 w-5 shrink-0 transition-colors ${parsedUrl.isValid
								? "text-primary"
								: "text-base-content/45 group-focus-within:text-primary"
							}`}
					/>

					<input
						id="web-media-url"
						type="url"
						inputMode="url"
						autoComplete="off"
						aria-label="Enlace del video"
						placeholder="Instagram, TikTok, X, Facebook, Pinterest..."
						value={url}
						onChange={(e) => setUrl(e.target.value)}
						className="h-full w-full min-w-0 bg-transparent text-sm font-medium text-base-content placeholder:font-normal placeholder:text-base-content/45 focus:outline-none disabled:cursor-not-allowed sm:text-[15px]"
					/>

					{hasText && (
						<button
							type="button"
							onClick={() => setUrl("")}
							aria-label="Limpiar enlace"
							className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
						>
							<X className="h-4 w-4" />
						</button>
					)}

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
				</div>

				{/* Smooth CSS Grid expansion for Media Preview */}
				<div
					className={`grid transition-[grid-template-rows,opacity,margin] duration-200 ease-out ${showPreviewBox
							? "mt-2.5 grid-rows-[1fr] opacity-100"
							: "mt-0 grid-rows-[0fr] opacity-0"
						}`}
				>
					<div className="overflow-hidden">
						{showPreviewBox && (
							<div className="surface-card flex items-center gap-3 rounded-2xl p-2.5">
								<div className="relative h-16 w-28 shrink-0 overflow-hidden rounded-xl bg-base-300">
									{mediaInfo?.thumbnailUrl && !thumbFailed ? (
										<img
											src={mediaInfo.thumbnailUrl}
											alt={mediaInfo.title}
											loading="lazy"
											decoding="async"
											referrerPolicy="no-referrer"
											onError={() => setThumbFailed(true)}
											className="h-full w-full object-cover"
										/>
									) : (
										<div className="flex h-full w-full items-center justify-center bg-primary/12 text-primary">
											<Globe className="h-5 w-5" />
										</div>
									)}

									{formattedDuration && (
										<span className="absolute right-1.5 bottom-1.5 rounded-md bg-black/80 px-1.5 py-0.5 font-mono text-[10px] font-semibold leading-none text-white">
											{formattedDuration}
										</span>
									)}
								</div>

								<div className="min-w-0 flex-1 space-y-1">
									{isLoadingInfo ? (
										<div
											className="space-y-2 py-1"
											aria-label="Obteniendo información del enlace"
										>
											<div className="h-3.5 w-4/5 animate-pulse rounded-md bg-base-300" />
											<div className="h-3 w-2/5 animate-pulse rounded-md bg-base-300/80" />
										</div>
									) : mediaInfo ? (
										<>
											<p
												title={mediaInfo.title}
												className="line-clamp-2 text-[13px] font-bold leading-snug text-base-content"
											>
												{mediaInfo.title}
											</p>
											<div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-base-content/60">
												{mediaInfo.author && (
													<span className="inline-flex min-w-0 items-center gap-1 truncate">
														<User className="h-3 w-3 shrink-0 opacity-75" />
														<span className="truncate">{mediaInfo.author}</span>
													</span>
												)}
												{formattedDuration && (
													<span className="inline-flex shrink-0 items-center gap-1 font-mono text-[11px] sm:hidden">
														<Clock className="h-3 w-3 opacity-75" />
														{formattedDuration}
													</span>
												)}
												<span className="rounded-md bg-primary/12 px-1.5 py-0.5 text-[10px] font-semibold text-primary">
													{mediaInfo.platform}
												</span>
												{mediaInfo.quality && (
													<span className="rounded-md bg-base-300/80 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-base-content/75">
														{mediaInfo.quality}
													</span>
												)}
											</div>
										</>
									) : (
										<p className="line-clamp-2 text-xs font-medium text-warning">
											{fetchError}
										</p>
									)}
								</div>
							</div>
						)}
					</div>
				</div>

				{/* Panel de Playlist detectada */}
				{hasActivePlaylist && (
					<div className="mt-2.5">
						<PlaylistPanel
							playlist={playlistInfo}
							isLoading={isLoadingPlaylist}
							error={playlistError}
							formatLabel={
								isAndroid ? "Video" : selectedFormatOption.shortLabel
							}
							onDownloadSelected={handleDownloadPlaylistSelected}
							onDismiss={
								playlistMeta.isPlaylistOnly
									? undefined
									: () => setDismissedPlaylistId(playlistMeta.playlistId)
							}
						/>
					</div>
				)}

				{/* Aviso claro de compatibilidad en Android */}
				{isAndroid && (
					<div
						className={`mt-2.5 flex items-start gap-2 rounded-2xl border px-3 py-2.5 text-xs ${
							parsedUrl.isValid &&
							!parsedUrl.isSupportedPlatform &&
							!hasActivePlaylist
								? "border-warning/50 bg-warning/10 text-warning"
								: "border-base-300/75 bg-base-100/60 text-base-content/70"
						}`}
					>
						{parsedUrl.isValid &&
						!parsedUrl.isSupportedPlatform &&
						!hasActivePlaylist ? (
							<>
								<AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
								<div className="space-y-0.5">
									<p className="font-semibold">
										Sitio no compatible en la versión móvil
									</p>
									<p className="text-[11px] opacity-85">
										En Android solo funcionan {SUPPORTED_PLATFORMS_LABEL} (vía
										RapidAPI). Los demás sitios están disponibles en la versión
										de PC.
									</p>
								</div>
							</>
						) : (
							<>
								<Smartphone className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
								<div className="space-y-0.5">
									<p className="inline-flex items-center gap-1 font-semibold text-base-content/85">
										<span>Compatibilidad móvil (Android)</span>
										<Info className="h-3 w-3 text-primary" />
									</p>
									<p className="text-[11px] text-base-content/60">
										Plataformas soportadas: {SUPPORTED_PLATFORMS_LABEL}.
									</p>
								</div>
							</>
						)}
					</div>
				)}

				{/* Validation hint */}
				<div
					className={`grid transition-[grid-template-rows,opacity,margin] duration-150 ease-out ${showInvalidHint
							? "mt-2 grid-rows-[1fr] opacity-100"
							: "mt-0 grid-rows-[0fr] opacity-0"
						}`}
				>
					<div className="overflow-hidden">
						<p className="flex items-center gap-1.5 px-1 text-xs font-medium text-warning">
							<AlertTriangle className="h-3.5 w-3.5 shrink-0" />
							Ingresa una URL válida (https://...)
						</p>
					</div>
				</div>
			</div>

			{/* 2. Action Card + Scalable Options */}
			<div className="surface-card space-y-3.5 rounded-3xl p-4 sm:p-5">
				<div className="flex items-center justify-between gap-2 px-1">
					<span className="inline-flex items-center gap-1.5 text-xs font-semibold text-base-content/75">
						<Globe className="h-3.5 w-3.5 text-primary" />
						{parsedUrl.isValid
							? (mediaInfo?.platform ?? parsedUrl.platform)
							: "Redes soportadas"}
					</span>

					{parsedUrl.isValid ? (
						<span className="rounded-lg bg-primary/12 px-2 py-0.5 font-mono text-[11px] font-semibold text-primary">
							{extensionPreview}
						</span>
					) : (
						<span className="truncate text-[11px] text-base-content/50">
							{SUPPORTED_PLATFORMS_LABEL}
						</span>
					)}
				</div>

				{!isAndroid && (
					<FormatSelector
						value={format}
						disabled={false}
						availableResolutions={mediaInfo?.availableResolutions ?? null}
						isLoadingResolutions={isLoadingInfo && parsedUrl.isValid}
						onChange={setFormat}
					/>
				)}

				<DownloadOptionsPanel
					idPrefix="web"
					isOpen={showOptions}
					disabled={false}
					extensionPreview={extensionPreview}
					customFilename={customFilename}
					defaultThumbnailUrl={mediaInfo?.thumbnailUrl ?? null}
					defaultMetadata={
						mediaInfo
							? {
									title: mediaInfo.title,
									artist: mediaInfo.author,
								}
							: null
					}
					mediaDurationSeconds={mediaInfo?.durationSeconds ?? null}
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
						disabled={isBusy || !hasText}
						whileTap={isBusy || !hasText ? undefined : { scale: 0.985 }}
						transition={{ duration: 0.12 }}
						className={`flex h-13 flex-1 items-center justify-center gap-2 rounded-2xl px-5 text-sm font-bold transition-all sm:text-[15px] ${isBusy
								? "cursor-wait bg-primary/85 text-primary-content"
								: hasText
									? "cursor-pointer bg-primary text-primary-content shadow-md shadow-primary/25 hover:brightness-105"
									: "cursor-not-allowed border border-base-300/90 bg-base-100/70 text-base-content/40"
							}`}
					>
						{isBusy ? (
							<>
								<Loader2 className="h-4.5 w-4.5 animate-spin" />
								<span>Descargando...</span>
							</>
						) : (
							<>
								<Download className="h-4.5 w-4.5" />
								<span>
									{isAndroid
										? "Descargar video"
										: `Descargar ${selectedFormatOption.shortLabel}`}
								</span>
							</>
						)}
					</m.button>

					<m.button
						type="button"
						disabled={!parsedUrl.isValid}
						whileTap={!parsedUrl.isValid ? undefined : { scale: 0.97 }}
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
