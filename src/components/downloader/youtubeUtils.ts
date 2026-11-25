export type YouTubeContentKind = "video" | "shorts" | "music" | "live";

export interface ParsedYouTubeUrl {
	isValid: boolean;
	videoId: string | null;
	kind: YouTubeContentKind;
	thumbnailUrl: string | null;
}

const VIDEO_ID_REGEX = /^[a-zA-Z0-9_-]{11}$/;

export function parseYouTubeUrl(rawUrl: string): ParsedYouTubeUrl {
	const trimmed = rawUrl.trim();
	if (!trimmed) {
		return { isValid: false, videoId: null, kind: "video", thumbnailUrl: null };
	}

	try {
		const parsed = new URL(trimmed);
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
				videoId: null,
				kind: "video",
				thumbnailUrl: null,
			};
		}

		let videoId: string | null = null;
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
			videoId,
			kind,
			thumbnailUrl: videoId
				? `https://i.ytimg.com/vi/${videoId}/mqdefault.jpg`
				: null,
		};
	} catch {
		return { isValid: false, videoId: null, kind: "video", thumbnailUrl: null };
	}
}

export function isValidYouTubeUrl(rawUrl: string): boolean {
	return parseYouTubeUrl(rawUrl).isValid;
}
