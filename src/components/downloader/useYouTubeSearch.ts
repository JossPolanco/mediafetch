import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

export interface YouTubeSearchItem {
	videoId: string;
	url: string;
	title: string;
	channel: string | null;
	durationText: string | null;
	thumbnailUrl: string;
}

const MAX_RESULTS = 5;
const searchCache = new Map<string, YouTubeSearchItem[]>();

export function useYouTubeSearch(query: string, enabled: boolean) {
	const trimmed = query.trim();
	const cacheKey = trimmed.toLowerCase();

	const [results, setResults] = useState<YouTubeSearchItem[]>(() =>
		enabled && cacheKey ? (searchCache.get(cacheKey) ?? []) : [],
	);
	const [isSearching, setIsSearching] = useState<boolean>(false);
	const [searchError, setSearchError] = useState<string | null>(null);
	const [hasSearched, setHasSearched] = useState<boolean>(false);

	const requestIdRef = useRef(0);

	const runSearch = useCallback(async (rawQuery: string) => {
		const q = rawQuery.trim();
		const key = q.toLowerCase();

		if (q.length < 2) {
			setResults([]);
			setIsSearching(false);
			setSearchError(null);
			setHasSearched(false);
			return;
		}

		const cached = searchCache.get(key);
		if (cached) {
			setResults(cached);
			setIsSearching(false);
			setSearchError(null);
			setHasSearched(true);
			return;
		}

		const currentId = ++requestIdRef.current;
		setIsSearching(true);
		setSearchError(null);

		try {
			const data = await invoke<YouTubeSearchItem[]>("search_youtube_videos", {
				query: q,
				limit: MAX_RESULTS,
			});

			if (requestIdRef.current !== currentId) return;

			const sliced = data.slice(0, MAX_RESULTS);
			searchCache.set(key, sliced);
			setResults(sliced);
			setHasSearched(true);
		} catch (err: unknown) {
			if (requestIdRef.current !== currentId) return;
			const message =
				typeof err === "string"
					? err
					: err instanceof Error
						? err.message
						: "No se pudo completar la búsqueda en YouTube.";
			setResults([]);
			setSearchError(message);
			setHasSearched(true);
		} finally {
			if (requestIdRef.current === currentId) {
				setIsSearching(false);
			}
		}
	}, []);

	// Búsqueda automática con debounce suave al escribir >= 3 caracteres
	useEffect(() => {
		if (!enabled || trimmed.length < 3) {
			if (!enabled) {
				requestIdRef.current += 1;
				setResults([]);
				setIsSearching(false);
				setSearchError(null);
				setHasSearched(false);
			} else if (trimmed.length < 2) {
				setResults([]);
				setSearchError(null);
				setHasSearched(false);
			}
			return;
		}

		const cached = searchCache.get(cacheKey);
		if (cached) {
			setResults(cached);
			setIsSearching(false);
			setSearchError(null);
			setHasSearched(true);
			return;
		}

		const timer = window.setTimeout(() => {
			void runSearch(trimmed);
		}, 580);

		return () => {
			window.clearTimeout(timer);
		};
	}, [trimmed, cacheKey, enabled, runSearch]);

	const searchNow = useCallback(() => {
		void runSearch(trimmed);
	}, [runSearch, trimmed]);

	return {
		results,
		isSearching,
		searchError,
		hasSearched,
		searchNow,
	};
}
