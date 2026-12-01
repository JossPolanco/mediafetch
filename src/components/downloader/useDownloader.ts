import {
	DOWNLOAD_PROGRESS_EVENT,
	type DownloadFormat,
	type DownloadOptions,
	type DownloadProgressEvent,
	type DownloadState,
} from "./types";
import {
	getAndroidBridge,
	stopAndroidForegroundNotification,
	updateAndroidForegroundNotification,
	type AndroidExportResult,
} from "./androidBridge";
import type { DownloadRunOutcome } from "./useDownloadQueue";
import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { isValidYouTubeUrl } from "./youtubeUtils";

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
	return parts[parts.length - 1] || "youtube_download";
}

export interface UseDownloaderReturn {
	state: DownloadState;
	isBusy: boolean;
	startDownload: (
		url: string,
		format: DownloadFormat,
		customFilename?: string,
		options?: DownloadOptions | null,
	) => Promise<DownloadRunOutcome>;
	cancelDownload: () => Promise<void>;
	pauseDownload: () => Promise<void>;
	resumeDownload: () => Promise<void>;
	resetStatus: () => void;
}

export function useDownloader(): UseDownloaderReturn {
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
							payload.stage === "converting"
								? "Convirtiendo en servidor..."
								: payload.stage === "paused"
									? "Descarga en pausa"
									: "Descargando de YouTube";
						updateAndroidForegroundNotification(
							title,
							payload.message,
							payload.progress,
						);
						lastNotifTsRef.current = now;
					}
				}
			}

			// En Android, el archivo primero termina en la carpeta privada y luego se mueve
			// a /Almacenamiento interno/Download/. Mantenemos estado "downloading" hasta moverlo.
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
				console.error("[downloader] Error registrando listener de Tauri:", err);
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
			format: DownloadFormat,
			customFilename?: string,
			options?: DownloadOptions | null,
		): Promise<DownloadRunOutcome> => {
			const trimmedUrl = url.trim();
			const trimmedName = customFilename?.trim() ?? "";

			if (!trimmedUrl) {
				const msg = "Por favor ingresa un enlace de YouTube.";
				setState({
					...INITIAL_STATE,
					stage: "error",
					message: msg,
					error: msg,
				});
				return { status: "error", error: msg };
			}

			if (!isValidYouTubeUrl(trimmedUrl)) {
				const msg =
					"El enlace no parece ser una URL válida de YouTube (youtube.com o youtu.be).";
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
				message: "Enviando solicitud al backend...",
				progress: 0,
			});

			try {
				updateAndroidForegroundNotification(
					"Iniciando descarga",
					"Preparando solicitud...",
					null,
				);

				const savedPath = await invoke<string>("start_download", {
					url: trimmedUrl,
					format,
					customFilename: trimmedName.length > 0 ? trimmedName : null,
					options: options ?? null,
				});

				let finalPath = savedPath;
				let finalName = extractBasename(savedPath);
				let contentUri: string | null = null;
				let resolvedMime: string | null =
					format === "mp3" ? "audio/mpeg" : "video/mp4";

				// En Android, mover a la carpeta pública /Almacenamiento interno/Download/ vía MediaStore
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
			console.error("[downloader] Error al cancelar:", err);
		}
	}, []);

	const pauseDownload = useCallback(async () => {
		try {
			await invoke("pause_download");
		} catch (err) {
			console.error("[downloader] Error al pausar:", err);
		}
	}, []);

	const resumeDownload = useCallback(async () => {
		try {
			await invoke("resume_download");
		} catch (err) {
			console.error("[downloader] Error al reanudar:", err);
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
