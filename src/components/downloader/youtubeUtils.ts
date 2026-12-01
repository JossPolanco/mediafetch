export type YouTubeContentKind = "video" | "shorts" | "music" | "live";

export type YouTubeInputMode = "empty" | "url" | "search";

export interface ParsedYouTubeUrl {
	isValid: boolean;
	normalizedUrl: string | null;
	videoId: string | null;
	playlistId: string | null;
	isPlaylistOnly: boolean;
	kind: YouTubeContentKind;
	thumbnailUrl: string | null;
}

const VIDEO_ID_REGEX = /^[a-zA-Z0-9_-]{11}$/;
const URL_LIKE_REGEX =
	/^(https?:\/\/|www\.|(?:m\.|music\.)?youtube\.com\/|youtu\.be\/|[a-z0-9-]+\.[a-z]{2,}\/\S+)/i;

export function looksLikeUrl(raw: string): boolean {
	const trimmed = raw.trim();
	if (!trimmed || /\s/.test(trimmed)) {
		return false;
	}
	return URL_LIKE_REGEX.test(trimmed);
}

export function detectYouTubeInputMode(raw: string): YouTubeInputMode {
	const trimmed = raw.trim();
	if (!trimmed) {
		return "empty";
	}
	return looksLikeUrl(trimmed) ? "url" : "search";
}

export function parseYouTubeUrl(rawUrl: string): ParsedYouTubeUrl {
	const trimmed = rawUrl.trim();
	if (!trimmed) {
		return {
			isValid: false,
			normalizedUrl: null,
			videoId: null,
			playlistId: null,
			isPlaylistOnly: false,
			kind: "video",
			thumbnailUrl: null,
		};
	}

	const candidateUrl =
		trimmed.startsWith("http://") || trimmed.startsWith("https://")
			? trimmed
			: looksLikeUrl(trimmed)
				? `https://${trimmed}`
				: trimmed;

	try {
		const parsed = new URL(candidateUrl);
		const host = parsed.hostname.toLowerCase();
		const isProtocolOk =
			parsed.protocol === "http:" || parsed.protocol === "https:";
		const isYouTubeHost =
			host === "youtu.be" ||
			host === "youtube.com" ||
			host.endsWith(".youtube.com");

		if (!isProtocolOk || !isYouTubeHost) {
			return {
				isValid: false,
				normalizedUrl: null,
				videoId: null,
				playlistId: null,
				isPlaylistOnly: false,
				kind: "video",
				thumbnailUrl: null,
			};
		}

		let videoId: string | null = null;
		const listParam = parsed.searchParams.get("list")?.trim() || null;
		let kind: YouTubeContentKind =
			host === "music.youtube.com" ? "music" : "video";

		if (host === "youtu.be") {
			const candidate = parsed.pathname.split("/").filter(Boolean)[0] ?? null;
			if (candidate && VIDEO_ID_REGEX.test(candidate)) {
				videoId = candidate;
			}
		} else {
			const segments = parsed.pathname.split("/").filter(Boolean);
			if (segments[0] === "shorts" && segments[1]) {
				kind = "shorts";
				if (VIDEO_ID_REGEX.test(segments[1])) {
					videoId = segments[1];
				}
			} else if (segments[0] === "live" && segments[1]) {
				kind = "live";
				if (VIDEO_ID_REGEX.test(segments[1])) {
					videoId = segments[1];
				}
			} else {
				const vParam = parsed.searchParams.get("v");
				if (vParam && VIDEO_ID_REGEX.test(vParam)) {
					videoId = vParam;
				}
			}
		}

		return {
			isValid: true,
			normalizedUrl: parsed.toString(),
			videoId,
			playlistId: listParam,
			isPlaylistOnly: listParam !== null && videoId === null,
			kind,
			thumbnailUrl: videoId
				? `https://i.ytimg.com/vi/${videoId}/mqdefault.jpg`
				: null,
		};
	} catch {
		return {
			isValid: false,
			normalizedUrl: null,
			videoId: null,
			playlistId: null,
			isPlaylistOnly: false,
			kind: "video",
			thumbnailUrl: null,
		};
	}
}

export function isValidYouTubeUrl(rawUrl: string): boolean {
	return parseYouTubeUrl(rawUrl).isValid;
}
