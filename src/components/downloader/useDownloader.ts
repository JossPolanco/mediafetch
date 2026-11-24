import { DOWNLOAD_PROGRESS_EVENT, type DownloadFormat, type DownloadProgressEvent, type DownloadState, } from "./types";
import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";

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

function isValidYouTubeUrl(rawUrl: string): boolean {
	try {
		const parsed = new URL(rawUrl.trim());
		const host = parsed.hostname.toLowerCase();
		return (
			(parsed.protocol === "http:" || parsed.protocol === "https:") &&
			(host === "youtu.be" ||
				host === "youtube.com" ||
				host.endsWith(".youtube.com"))
		);
	} catch {
		return false;
	}
}

export interface UseDownloaderReturn {
	state: DownloadState;
	isBusy: boolean;
	startDownload: (
		url: string,
		format: DownloadFormat,
		customFilename?: string,
	) => Promise<void>;
	resetStatus: () => void;
}

export function useDownloader(): UseDownloaderReturn {
	const [state, setState] = useState<DownloadState>(INITIAL_STATE);

	useEffect(() => {
		let isMounted = true;
		let unlistenFn: (() => void) | null = null;

		listen<DownloadProgressEvent>(DOWNLOAD_PROGRESS_EVENT, (event) => {
			if (!isMounted) return;
			const payload = event.payload;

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
		): Promise<void> => {
			const trimmedUrl = url.trim();
			const trimmedName = customFilename?.trim() ?? "";

			if (!trimmedUrl) {
				setState({
					...INITIAL_STATE,
					stage: "error",
					message: "Por favor ingresa un enlace de YouTube.",
					error: "Por favor ingresa un enlace de YouTube.",
				});
				return;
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
				return;
			}

			setState({
				...INITIAL_STATE,
				stage: "starting",
				message: "Enviando solicitud al backend...",
				progress: 0,
			});

			try {
				const savedPath = await invoke<string>("start_download", {
					url: trimmedUrl,
					format,
					customFilename: trimmedName.length > 0 ? trimmedName : null,
				});

				setState((prev) =>
					prev.stage === "completed"
						? prev
						: {
							...prev,
							stage: "completed",
							progress: 100,
							filePath: savedPath,
							message: "Descarga completada correctamente.",
							error: null,
						},
				);
			} catch (err: unknown) {
				const errorMessage =
					typeof err === "string"
						? err
						: err instanceof Error
							? err.message
							: "Ocurrió un error inesperado durante la descarga.";

				setState((prev) => ({
					...prev,
					stage: "error",
					message: errorMessage,
					error: errorMessage,
				}));
			}
		},
		[],
	);

	const resetStatus = useCallback(() => {
		setState(INITIAL_STATE);
	}, []);

	const isBusy =
		state.stage === "starting" ||
		state.stage === "converting" ||
		state.stage === "downloading";

	return {
		state,
		isBusy,
		startDownload,
		resetStatus,
	};
}
