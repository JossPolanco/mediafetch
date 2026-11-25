import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export interface VideoMetadata {
	title: string;
	channel: string | null;
	durationSeconds: number | null;
	thumbnailUrl: string | null;
}

const metadataCache = new Map<string, VideoMetadata>();

export function formatDuration(totalSeconds: number): string {
	const safe = Math.max(0, Math.floor(totalSeconds));
	const hours = Math.floor(safe / 3600);
	const minutes = Math.floor((safe % 3600) / 60);
	const seconds = safe % 60;

	if (hours > 0) {
		return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
	}
	return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function useVideoMetadata(
	url: string,
	isValid: boolean,
	videoId: string | null,
) {
	const cacheKey = videoId ?? url.trim();
	const [metadata, setMetadata] = useState<VideoMetadata | null>(() =>
		isValid && cacheKey ? (metadataCache.get(cacheKey) ?? null) : null,
	);
	const [isLoading, setIsLoading] = useState<boolean>(false);

	useEffect(() => {
		const trimmed = url.trim();
		if (!isValid || !trimmed) {
			setMetadata(null);
			setIsLoading(false);
			return;
		}

		const cached = metadataCache.get(cacheKey);
		if (cached) {
			setMetadata(cached);
			setIsLoading(false);
			return;
		}

		let cancelled = false;
		setIsLoading(true);
		setMetadata(null);

		const timer = window.setTimeout(async () => {
			try {
				const data = await invoke<VideoMetadata>("get_video_info", {
					url: trimmed,
					videoId,
				});
				if (!cancelled) {
					metadataCache.set(cacheKey, data);
					setMetadata(data);
				}
			} catch {
				// Fallback opcional si se prueba en navegador web fuera de Tauri
				try {
					const resp = await fetch(
						`https://www.youtube.com/oembed?url=${encodeURIComponent(trimmed)}&format=json`,
					);
					if (resp.ok) {
						const json = (await resp.json()) as {
							title?: string;
							author_name?: string;
							thumbnail_url?: string;
						};
						if (!cancelled && json.title) {
							const fallbackData: VideoMetadata = {
								title: json.title,
								channel: json.author_name ?? null,
								durationSeconds: null,
								thumbnailUrl: json.thumbnail_url ?? null,
							};
							metadataCache.set(cacheKey, fallbackData);
							setMetadata(fallbackData);
						}
					}
				} catch {
					// Si no hay red o el video es privado, mantenemos la vista previa básica
				}
			} finally {
				if (!cancelled) {
					setIsLoading(false);
				}
			}
		}, 240);

		return () => {
			cancelled = true;
			window.clearTimeout(timer);
		};
	}, [url, isValid, videoId, cacheKey]);

	return { metadata, isLoading };
}
