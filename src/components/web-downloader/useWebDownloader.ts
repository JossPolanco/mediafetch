import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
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

interface AndroidExportResult {
	ok: boolean;
	path?: string;
	fileName?: string;
	error?: string;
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

	useEffect(() => {
		let isMounted = true;
		let unlistenFn: (() => void) | null = null;
		const hasAndroidBridge =
			typeof window !== "undefined" &&
			typeof window.AndroidDownloads?.saveToPublicDownloads === "function";

		listen<DownloadProgressEvent>(DOWNLOAD_PROGRESS_EVENT, (event) => {
			if (!isMounted) return;
			const payload = event.payload;

			if (hasAndroidBridge && payload.stage === "completed") {
				setState({
					stage: "downloading",
					message: "Guardando en Descargas...",
					progress: 99,
					downloadedBytes: payload.downloadedBytes,
					totalBytes: payload.totalBytes,
					filePath: null,
					fileName: payload.fileName,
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

				const androidBridge =
					typeof window !== "undefined" ? window.AndroidDownloads : undefined;
				if (androidBridge?.saveToPublicDownloads) {
					const ext = mediaInfo?.extension ?? finalName.split(".").pop() ?? "mp4";
					const mimeType = mimeTypeForExtension(ext);
					const rawResult = androidBridge.saveToPublicDownloads(
						savedPath,
						finalName,
						mimeType,
					);
					const parsed = JSON.parse(rawResult) as AndroidExportResult;
					if (!parsed.ok || !parsed.path) {
						throw new Error(
							parsed.error || "No se pudo guardar en la carpeta Descargas.",
						);
					}
					finalPath = parsed.path;
					finalName = parsed.fileName ?? finalName;
				}

				setState((prev) => ({
					...prev,
					stage: "completed",
					progress: 100,
					filePath: finalPath,
					fileName: finalName,
					message: `Guardado en Descargas: ${finalName}`,
					error: null,
				}));
				return { status: "completed" };
			} catch (err: unknown) {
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
