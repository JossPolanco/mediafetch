import { AlertTriangle, Check, ChevronDown, ClipboardPaste, Clock, Download, FileEdit, Link2, Loader2, RefreshCw, Search, SlidersHorizontal, Sparkles, User, X, } from "lucide-react";
import { type FormEvent, type KeyboardEvent, useEffect, useMemo, useState } from "react";
import { useYouTubeSearch, type YouTubeSearchItem } from "./useYouTubeSearch";
import { detectYouTubeInputMode, parseYouTubeUrl } from "./youtubeUtils";
import { formatDuration, useVideoMetadata } from "./useVideoMetadata";
import { YouTubeSearchResults } from "./YouTubeSearchResults";
import { FORMAT_OPTIONS, type DownloadFormat } from "./types";
import { DownloadStatus } from "./DownloadStatus";
import { FormatSelector } from "./FormatSelector";
import { useDownloader } from "./useDownloader";
import { m } from "motion/react";

const KIND_LABELS = {
	video: "YouTube",
	shorts: "Shorts",
	music: "YouTube Music",
	live: "En vivo",
} as const;

export function DownloaderForm() {
	const [inputValue, setInputValue] = useState<string>("");
	const [selectedSearchVideo, setSelectedSearchVideo] =
		useState<YouTubeSearchItem | null>(null);
	const [customFilename, setCustomFilename] = useState<string>("");
	const [format, setFormat] = useState<DownloadFormat>("mp3");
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

	const selectedOption =
		FORMAT_OPTIONS.find((option) => option.value === format) ??
		FORMAT_OPTIONS[0];
	const extensionPreview = selectedOption.extension;

	const inputMode = useMemo(() => detectYouTubeInputMode(inputValue), [inputValue]);
	const parsedUrl = useMemo(
		() => (inputMode === "url" ? parseYouTubeUrl(inputValue) : parseYouTubeUrl("")),
		[inputMode, inputValue],
	);

	const hasText = inputValue.trim().length > 0;
	const hasCustomFilename = customFilename.trim().length > 0;
	const isSearchMode = inputMode === "search";
	const showInvalidUrlHint =
		inputMode === "url" && inputValue.trim().length > 8 && !parsedUrl.isValid;

	// Modo 1 (Enlace directo): obtiene metadatos del video exacto
	const { metadata, isLoading: isLoadingMetadata } = useVideoMetadata(
		parsedUrl.normalizedUrl ?? inputValue,
		inputMode === "url" && parsedUrl.isValid,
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
		if (inputMode === "url" && parsedUrl.isValid) {
			return parsedUrl.normalizedUrl ?? inputValue.trim();
		}
		if (isSearchMode && selectedSearchVideo) {
			return selectedSearchVideo.url;
		}
		return null;
	}, [inputMode, parsedUrl, inputValue, isSearchMode, selectedSearchVideo]);

	const hasSelectedVideo = activeDownloadUrl !== null;
	const controlsDisabled = isBusy || !hasSelectedVideo;

	useEffect(() => {
		setThumbFailed(false);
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

	const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
		event.preventDefault();
		if (!activeDownloadUrl) {
			if (isSearchMode) {
				searchNow();
			}
			return;
		}
		await startDownload(activeDownloadUrl, format, customFilename);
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
		if (inputMode === "url" && parsedUrl.isValid) {
			return {
				fromSearch: false,
				thumbnailUrl: parsedUrl.thumbnailUrl ?? metadata?.thumbnailUrl ?? null,
				title: metadata?.title ?? null,
				channel: metadata?.channel ?? null,
				durationText:
					metadata?.durationSeconds != null
						? formatDuration(metadata.durationSeconds)
						: null,
				kind: parsedUrl.kind,
				isLoading: isLoadingMetadata,
			};
		}

		if (isSearchMode && selectedSearchVideo) {
			return {
				fromSearch: true,
				thumbnailUrl: selectedSearchVideo.thumbnailUrl,
				title: selectedSearchVideo.title,
				channel: selectedSearchVideo.channel,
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
						disabled={isBusy}
						onChange={(e) => handleInputChange(e.target.value)}
						onKeyDown={handleInputKeyDown}
						className="h-full w-full min-w-0 bg-transparent text-sm font-medium text-base-content placeholder:font-normal placeholder:text-base-content/45 focus:outline-none disabled:cursor-not-allowed sm:text-[15px]"
					/>

					{hasText && !isBusy && (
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
							whileTap={isBusy ? undefined : { scale: 0.96 }}
							onClick={searchNow}
							disabled={isBusy || inputValue.trim().length < 2}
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
							whileTap={isBusy ? undefined : { scale: 0.96 }}
							onClick={handlePasteUrl}
							disabled={isBusy}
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
					onChange={setFormat}
				/>

				{/* Scalable Progressive-Disclosure Options Accordion */}
				<div className="rounded-2xl border border-base-300/75 bg-base-100/55">
					<button
						type="button"
						disabled={controlsDisabled}
						aria-expanded={showOptions}
						aria-controls="download-options-panel"
						onClick={() => setShowOptions((prev) => !prev)}
						className="flex h-11 w-full items-center justify-between gap-3 px-3.5 text-left text-xs font-semibold text-base-content/80 transition-colors hover:text-base-content disabled:cursor-not-allowed disabled:opacity-50"
					>
						<span className="flex items-center gap-2">
							<SlidersHorizontal className="h-3.5 w-3.5 text-primary" />
							<span>Opciones</span>
						</span>

						<span className="flex min-w-0 items-center gap-2">
							{hasCustomFilename ? (
								<span className="max-w-36 truncate rounded-lg bg-primary/12 px-2 py-0.5 font-mono text-[11px] font-semibold text-primary">
									{customFilename.trim()}
									{extensionPreview}
								</span>
							) : (
								<span className="text-[11px] font-medium text-base-content/45">
									Automático
								</span>
							)}

							<m.span
								aria-hidden="true"
								initial={false}
								animate={{ rotate: showOptions ? 180 : 0 }}
								transition={{ duration: 0.2, ease: "easeOut" }}
								className="inline-flex text-base-content/50 will-change-transform"
							>
								<ChevronDown className="h-4 w-4" />
							</m.span>
						</span>
					</button>

					<div
						id="download-options-panel"
						aria-hidden={!showOptions}
						className={`grid transition-[grid-template-rows,opacity] duration-220 ease-out ${showOptions
							? "grid-rows-[1fr] opacity-100"
							: "grid-rows-[0fr] opacity-0"
							}`}
					>
						<div className="overflow-hidden">
							<div className="border-t border-base-300/70 p-3.5">
								<div className="space-y-3">
									<div className="space-y-1.5">
										<label
											htmlFor="custom-filename"
											className="block text-xs font-medium text-base-content/70"
										>
											Nombre del archivo
										</label>

										<label className="group flex h-11 w-full items-center gap-2 rounded-xl border border-base-300 bg-base-200 px-3 transition-colors focus-within:border-primary">
											<FileEdit className="h-4 w-4 shrink-0 text-base-content/45 transition-colors group-focus-within:text-primary" />
											<input
												id="custom-filename"
												type="text"
												autoComplete="off"
												maxLength={120}
												tabIndex={showOptions ? 0 : -1}
												placeholder="Usar título original"
												value={customFilename}
												disabled={controlsDisabled}
												onChange={(e) => setCustomFilename(e.target.value)}
												className="h-full w-full min-w-0 bg-transparent text-sm text-base-content placeholder:text-base-content/40 focus:outline-none disabled:cursor-not-allowed"
											/>
											{hasCustomFilename && !controlsDisabled && (
												<button
													type="button"
													tabIndex={showOptions ? 0 : -1}
													onClick={() => setCustomFilename("")}
													aria-label="Limpiar nombre"
													className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-base-content/50 hover:bg-base-300/70 hover:text-base-content"
												>
													<X className="h-3.5 w-3.5" />
												</button>
											)}
											<span className="shrink-0 font-mono text-xs font-semibold text-primary">
												{extensionPreview}
											</span>
										</label>
									</div>
								</div>
							</div>
						</div>
					</div>
				</div>

				{/* Primary CTA */}
				<m.button
					type="submit"
					disabled={controlsDisabled}
					whileTap={controlsDisabled ? undefined : { scale: 0.985 }}
					transition={{ duration: 0.12 }}
					className={`flex h-13 w-full items-center justify-center gap-2 rounded-2xl px-5 text-sm font-bold transition-all sm:text-[15px] ${isBusy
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
			</div>

			{/* 3. Live Status & Progress */}
			<DownloadStatus
				state={state}
				onDismiss={resetStatus}
				onCancel={cancelDownload}
				onPause={pauseDownload}
				onResume={resumeDownload}
			/>
		</m.form>
	);
}
