import { AlertTriangle, Check, ChevronDown, ClipboardPaste, Clock, Download, FileEdit, Globe, Link2, Loader2, SlidersHorizontal, User, X, } from "lucide-react";
import { useWebDownloader, useWebMediaInfo } from "./useWebDownloader";
import { type FormEvent, useEffect, useMemo, useState } from "react";
import { parseWebUrl, SUPPORTED_PLATFORMS_LABEL } from "./webUtils";
import { DownloadStatus, formatDuration } from "../downloader";
import { m } from "motion/react";

export function WebDownloaderForm() {
	const [url, setUrl] = useState<string>("");
	const [customFilename, setCustomFilename] = useState<string>("");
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
	} = useWebDownloader();

	const parsedUrl = useMemo(() => parseWebUrl(url), [url]);
	const hasText = url.trim().length > 0;
	const hasCustomFilename = customFilename.trim().length > 0;
	const showInvalidHint = hasText && url.trim().length > 8 && !parsedUrl.isValid;

	const isAndroid =
		typeof window !== "undefined" &&
		typeof window.AndroidDownloads?.saveToPublicDownloads === "function";

	// En escritorio (yt-dlp) previsualizamos cualquier URL válida; en Android solo plataformas RapidAPI
	const shouldFetchPreview =
		parsedUrl.isValid && (!isAndroid || parsedUrl.isSupportedPlatform);

	const {
		info: mediaInfo,
		isLoading: isLoadingInfo,
		fetchError,
	} = useWebMediaInfo(url, shouldFetchPreview);

	useEffect(() => {
		setThumbFailed(false);
	}, [mediaInfo?.thumbnailUrl, url]);

	const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
		event.preventDefault();
		await startDownload(url, mediaInfo, customFilename);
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

	const extensionPreview = `.${mediaInfo?.extension ?? "mp4"}`;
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
						disabled={isBusy}
						onChange={(e) => setUrl(e.target.value)}
						className="h-full w-full min-w-0 bg-transparent text-sm font-medium text-base-content placeholder:font-normal placeholder:text-base-content/45 focus:outline-none disabled:cursor-not-allowed sm:text-[15px]"
					/>

					{hasText && !isBusy && (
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

				{/* Scalable Options Accordion */}
				<div className="rounded-2xl border border-base-300/75 bg-base-100/55">
					<button
						type="button"
						disabled={isBusy}
						aria-expanded={showOptions}
						aria-controls="web-download-options-panel"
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
						id="web-download-options-panel"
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
											htmlFor="web-custom-filename"
											className="block text-xs font-medium text-base-content/70"
										>
											Nombre del archivo
										</label>

										<label className="group flex h-11 w-full items-center gap-2 rounded-xl border border-base-300 bg-base-200 px-3 transition-colors focus-within:border-primary">
											<FileEdit className="h-4 w-4 shrink-0 text-base-content/45 transition-colors group-focus-within:text-primary" />
											<input
												id="web-custom-filename"
												type="text"
												autoComplete="off"
												maxLength={120}
												tabIndex={showOptions ? 0 : -1}
												placeholder="Usar título original"
												value={customFilename}
												disabled={isBusy}
												onChange={(e) => setCustomFilename(e.target.value)}
												className="h-full w-full min-w-0 bg-transparent text-sm text-base-content placeholder:text-base-content/40 focus:outline-none disabled:cursor-not-allowed"
											/>
											{hasCustomFilename && !isBusy && (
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
					disabled={isBusy || !hasText}
					whileTap={isBusy || !hasText ? undefined : { scale: 0.985 }}
					transition={{ duration: 0.12 }}
					className={`flex h-13 w-full items-center justify-center gap-2 rounded-2xl px-5 text-sm font-bold transition-all sm:text-[15px] ${isBusy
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
							<span>Descargar video</span>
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
