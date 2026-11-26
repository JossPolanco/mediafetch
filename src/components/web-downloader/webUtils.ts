export type SupportedWebPlatform =
	| "Instagram"
	| "TikTok"
	| "Pinterest"
	| "Facebook"
	| "X"
	| "RuTube"
	| "Likee"
	| "Web";

export interface ParsedWebUrl {
	isValid: boolean;
	isSupportedPlatform: boolean;
	platform: SupportedWebPlatform;
}

export const SUPPORTED_PLATFORMS_LABEL =
	"Instagram · TikTok · X · Facebook · Pinterest · RuTube · Likee";

export function parseWebUrl(rawUrl: string): ParsedWebUrl {
	const trimmed = rawUrl.trim();
	if (!trimmed) {
		return { isValid: false, isSupportedPlatform: false, platform: "Web" };
	}

	try {
		const parsed = new URL(trimmed);
		const isProtocolOk =
			parsed.protocol === "http:" || parsed.protocol === "https:";
		if (!isProtocolOk || !parsed.hostname.includes(".")) {
			return { isValid: false, isSupportedPlatform: false, platform: "Web" };
		}

		const host = parsed.hostname.toLowerCase();
		if (host.includes("instagram.com") || host.includes("instagr.am")) {
			return { isValid: true, isSupportedPlatform: true, platform: "Instagram" };
		}
		if (host.includes("tiktok.com")) {
			return { isValid: true, isSupportedPlatform: true, platform: "TikTok" };
		}
		if (host.includes("pinterest.") || host.includes("pin.it")) {
			return { isValid: true, isSupportedPlatform: true, platform: "Pinterest" };
		}
		if (
			host.includes("facebook.com") ||
			host.includes("fb.watch") ||
			host.includes("fb.com")
		) {
			return { isValid: true, isSupportedPlatform: true, platform: "Facebook" };
		}
		if (host === "x.com" || host.endsWith(".x.com") || host.includes("twitter.com")) {
			return { isValid: true, isSupportedPlatform: true, platform: "X" };
		}
		if (host.includes("rutube.ru")) {
			return { isValid: true, isSupportedPlatform: true, platform: "RuTube" };
		}
		if (host.includes("likee.")) {
			return { isValid: true, isSupportedPlatform: true, platform: "Likee" };
		}

		return { isValid: true, isSupportedPlatform: false, platform: "Web" };
	} catch {
		return { isValid: false, isSupportedPlatform: false, platform: "Web" };
	}
}

export function mimeTypeForExtension(extension: string): string {
	const ext = extension.trim().replace(/^\./, "").toLowerCase();
	switch (ext) {
		case "mp3":
			return "audio/mpeg";
		case "m4a":
			return "audio/mp4";
		case "webm":
			return "video/webm";
		case "mov":
			return "video/quicktime";
		case "jpg":
		case "jpeg":
			return "image/jpeg";
		case "png":
			return "image/png";
		case "webp":
			return "image/webp";
		default:
			return "video/mp4";
	}
}
