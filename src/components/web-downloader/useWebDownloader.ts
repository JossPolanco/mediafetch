import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import {
	getAndroidBridge,
	stopAndroidForegroundNotification,
	updateAndroidForegroundNotification,
	type AndroidExportResult,
} from "../downloader/androidBridge";
import {
	DOWNLOAD_PROGRESS_EVENT,
	type DownloadFormat,
	type DownloadOptions,
	type DownloadProgressEvent,
	type DownloadState,
} from "../downloader/types";
import type { DownloadRunOutcome } from "../downloader/useDownloadQueue";
import { mimeTypeForExtension, parseWebUrl } from "./webUtils";

export interface WebMediaInfo {
	platform: string;
	title: string;
	author: string | null;
	durationSeconds: number | null;
	thumbnailUrl: string | null;
	downloadUrl: string;
	extension: string;
	quality: string | null;
	availableResolutions?: number[] | null;
}

const webMediaCache = new Map<string, WebMediaInfo>();

const INITIAL_STATE: DownloadState = {
	stage: "idle",
	message: "",
	progress: null,
	downloadedBytes: null,
	totalBytes: null,
	filePath: null,
	fileName: null,
	contentUri: null,
	mimeType: null,
	error: null,
};

function extractBasename(filePath: string): string {
	const parts = filePath.split(/[\\/]/);
	return parts[parts.length - 1] || "web_download";
}

export function useWebMediaInfo(url: string, enabled: boolean) {
	const trimmed = url.trim();
	const [info, setInfo] = useState<WebMediaInfo | null>(() =>
		enabled && trimmed ? (webMediaCache.get(trimmed) ?? null) : null,
	);
	const [isLoading, setIsLoading] = useState<boolean>(false);
	const [fetchError, setFetchError] = useState<string | null>(null);

	useEffect(() => {
		if (!enabled || !trimmed) {
			setInfo(null);
			setIsLoading(false);
			setFetchError(null);
			return;
		}

		const cached = webMediaCache.get(trimmed);
		if (cached) {
			setInfo(cached);
			setIsLoading(false);
			setFetchError(null);
			return;
		}

		let cancelled = false;
		setIsLoading(true);
		setInfo(null);
		setFetchError(null);

		const timer = window.setTimeout(async () => {
			try {
				const data = await invoke<WebMediaInfo>("get_web_media_info", {
					url: trimmed,
				});
				if (!cancelled) {
					webMediaCache.set(trimmed, data);
					setInfo(data);
				}
			} catch (err: unknown) {
				if (!cancelled) {
					const msg =
						typeof err === "string"
							? err
							: err instanceof Error
								? err.message
								: "No se pudo obtener la información del enlace.";
					setFetchError(msg);
				}
			} finally {
				if (!cancelled) {
					setIsLoading(false);
				}
			}
		}, 400);

		return () => {
			cancelled = true;
			window.clearTimeout(timer);
		};
	}, [trimmed, enabled]);

	return { info, isLoading, fetchError };
}

export function useWebDownloader() {
	const [state, setState] = useState<DownloadState>(INITIAL_STATE);
	const lastNotifTsRef = useRef<number>(0);

	useEffect(() => {
		let isMounted = true;
		let unlistenFn: (() => void) | null = null;
		const hasAndroidBridge =
			typeof getAndroidBridge()?.saveToPublicDownloads === "function";

		listen<DownloadProgressEvent>(DOWNLOAD_PROGRESS_EVENT, (event) => {
			if (!isMounted) return;
			const payload = event.payload;

			if (hasAndroidBridge) {
				const now = Date.now();
				if (
					payload.stage === "starting" ||
					payload.stage === "converting" ||
					payload.stage === "downloading" ||
					payload.stage === "paused"
				) {
					if (
						now - lastNotifTsRef.current >= 450 ||
						payload.stage === "starting" ||
						payload.stage === "paused"
					) {
						const title =
							payload.stage === "paused"
								? "Descarga en pausa"
								: "Descargando video web";
						updateAndroidForegroundNotification(
							title,
							payload.message,
							payload.progress,
						);
						lastNotifTsRef.current = now;
					}
				}
			}

			if (hasAndroidBridge && payload.stage === "completed") {
				updateAndroidForegroundNotification(
					"Guardando en Descargas...",
					payload.fileName ?? "Moviendo archivo",
					99,
				);
				setState({
					stage: "downloading",
					message: "Guardando en Descargas...",
					progress: 99,
					downloadedBytes: payload.downloadedBytes,
					totalBytes: payload.totalBytes,
					filePath: null,
					fileName: payload.fileName,
					contentUri: null,
					mimeType: null,
					error: null,
				});
				return;
			}

			setState({
				stage: payload.stage,
				message: payload.message,
				progress: payload.progress,
				downloadedBytes: payload.downloadedBytes,
				totalBytes: payload.totalBytes,
				filePath: payload.filePath,
				fileName: payload.fileName,
				contentUri: null,
				mimeType: null,
				error: payload.stage === "error" ? payload.message : null,
			});
		})
			.then((unlisten) => {
				if (isMounted) {
					unlistenFn = unlisten;
				} else {
					unlisten();
				}
			})
			.catch((err: unknown) => {
				console.error("[web-downloader] Error registrando listener:", err);
			});

		return () => {
			isMounted = false;
			if (unlistenFn) {
				unlistenFn();
			}
		};
	}, []);

	const startDownload = useCallback(
		async (
			url: string,
			mediaInfo?: WebMediaInfo | null,
			customFilename?: string,
			options?: DownloadOptions | null,
			format?: DownloadFormat | null,
		): Promise<DownloadRunOutcome> => {
			const trimmedUrl = url.trim();
			const trimmedName = customFilename?.trim() ?? "";

			if (!trimmedUrl || !parseWebUrl(trimmedUrl).isValid) {
				const msg = "Ingresa un enlace válido (http:// o https://).";
				setState({
					...INITIAL_STATE,
					stage: "error",
					message: msg,
					error: msg,
				});
				return { status: "error", error: msg };
			}

			setState({
				...INITIAL_STATE,
				stage: "starting",
				message: "Preparando descarga...",
				progress: 0,
			});

			try {
				updateAndroidForegroundNotification(
					"Iniciando descarga",
					"Obteniendo enlace...",
					null,
				);

				const savedPath = await invoke<string>("start_web_download", {
					url: trimmedUrl,
					directUrl: mediaInfo?.downloadUrl ?? null,
					suggestedTitle: mediaInfo?.title ?? null,
					extension: mediaInfo?.extension ?? null,
					customFilename: trimmedName.length > 0 ? trimmedName : null,
					format: format ?? null,
					options: options ?? null,
				});

				let finalPath = savedPath;
				let finalName = extractBasename(savedPath);
				let contentUri: string | null = null;
				const ext = mediaInfo?.extension ?? finalName.split(".").pop() ?? "mp4";
				let resolvedMime: string | null = mimeTypeForExtension(ext);

				const androidBridge = getAndroidBridge();
				if (androidBridge?.saveToPublicDownloads) {
					const rawResult = androidBridge.saveToPublicDownloads(
						savedPath,
						finalName,
						resolvedMime,
					);
					const parsed = JSON.parse(rawResult) as AndroidExportResult;
					if (!parsed.ok || !parsed.path) {
						throw new Error(
							parsed.error || "No se pudo guardar en la carpeta Descargas.",
						);
					}
					finalPath = parsed.path;
					finalName = parsed.fileName ?? finalName;
					contentUri = parsed.contentUri ?? null;
					resolvedMime = parsed.mimeType ?? resolvedMime;
					stopAndroidForegroundNotification(
						"Descarga completada",
						`Guardado en Descargas: ${finalName}`,
					);
				}

				setState((prev) => ({
					...prev,
					stage: "completed",
					progress: 100,
					filePath: finalPath,
					fileName: finalName,
					contentUri,
					mimeType: resolvedMime,
					message: `Guardado en Descargas: ${finalName}`,
					error: null,
				}));
				return { status: "completed" };
			} catch (err: unknown) {
				stopAndroidForegroundNotification();
				const errorMessage =
					typeof err === "string"
						? err
						: err instanceof Error
							? err.message
							: "Ocurrió un error inesperado durante la descarga.";

				if (errorMessage === "__DOWNLOAD_CANCELLED__") {
					setState({
						...INITIAL_STATE,
						stage: "cancelled",
						message: "Descarga cancelada.",
					});
					return { status: "cancelled" };
				}

				setState((prev) => ({
					...prev,
					stage: "error",
					message: errorMessage,
					error: errorMessage,
				}));
				return { status: "error", error: errorMessage };
			}
		},
		[],
	);

	const cancelDownload = useCallback(async () => {
		try {
			await invoke("cancel_download");
		} catch (err) {
			console.error("[web-downloader] Error al cancelar:", err);
		}
	}, []);

	const pauseDownload = useCallback(async () => {
		try {
			await invoke("pause_download");
		} catch (err) {
			console.error("[web-downloader] Error al pausar:", err);
		}
	}, []);

	const resumeDownload = useCallback(async () => {
		try {
			await invoke("resume_download");
		} catch (err) {
			console.error("[web-downloader] Error al reanudar:", err);
		}
	}, []);

	const resetStatus = useCallback(() => {
		setState(INITIAL_STATE);
	}, []);

	const isBusy =
		state.stage === "starting" ||
		state.stage === "converting" ||
		state.stage === "downloading" ||
		state.stage === "paused";

	return {
		state,
		isBusy,
		startDownload,
		cancelDownload,
		pauseDownload,
		resumeDownload,
		resetStatus,
	};
}
