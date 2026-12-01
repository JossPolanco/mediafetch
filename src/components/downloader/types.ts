export type DownloadFormat = string;

export interface PlaylistEntry {
	id: string;
	url: string;
	title: string;
	channel: string | null;
	durationSeconds: number | null;
	thumbnailUrl: string | null;
}

export interface PlaylistInfo {
	title: string;
	channel: string | null;
	entries: PlaylistEntry[];
}

export type Mp3BitrateOption = 128 | 192 | 256 | 320;

export const MP3_BITRATE_OPTIONS: readonly Mp3BitrateOption[] = [
	128, 192, 256, 320,
] as const;

export interface MediaMetadataTags {
	title?: string;
	artist?: string;
	album?: string;
	trackNumber?: string;
	year?: string;
	genre?: string;
}

export interface DownloadOptions {
	audioQuality?: number;
	startTime?: string;
	endTime?: string;
	audioLanguage?: string;
	addInfo?: boolean;
	allowExtendedDuration?: boolean;
	metadata?: MediaMetadataTags;
	embedThumbnail?: boolean;
	thumbnailUrl?: string;
	subfolder?: string;
}

export interface DownloadOptionsFormState {
	audioQuality: Mp3BitrateOption;
	startTime: string;
	endTime: string;
	audioLanguage: string;
	addInfo: boolean;
	allowExtendedDuration: boolean;
	embedThumbnail: boolean;
	customCoverDataUrl: string | null;
	customCoverName: string | null;
	metaTitle: string;
	metaArtist: string;
	metaAlbum: string;
	metaTrackNumber: string;
	metaYear: string;
	metaGenre: string;
}

export const INITIAL_DOWNLOAD_OPTIONS_STATE: DownloadOptionsFormState = {
	audioQuality: 320,
	startTime: "",
	endTime: "",
	audioLanguage: "",
	addInfo: false,
	allowExtendedDuration: false,
	embedThumbnail: true,
	customCoverDataUrl: null,
	customCoverName: null,
	metaTitle: "",
	metaArtist: "",
	metaAlbum: "",
	metaTrackNumber: "",
	metaYear: "",
	metaGenre: "",
};

export interface DownloadOptionsVisibility {
	showMetadata?: boolean;
	showEmbedThumbnail?: boolean;
	showTrim?: boolean;
	showAudioQuality?: boolean;
	showAudioLanguage?: boolean;
	showRapidApiFlags?: boolean;
}

export function isAndroidRuntime(): boolean {
	if (typeof window === "undefined") return false;
	const hasBridge =
		typeof (
			window as Window & {
				AndroidDownloads?: { saveToPublicDownloads?: unknown };
			}
		).AndroidDownloads?.saveToPublicDownloads === "function";
	return hasBridge || /android/i.test(navigator.userAgent);
}

export function buildDownloadOptionsPayload(
	state: DownloadOptionsFormState,
	visibility: DownloadOptionsVisibility,
	thumbnailUrl?: string | null,
): DownloadOptions | null {
	const options: DownloadOptions = {};

	if (visibility.showMetadata) {
		const metadata: MediaMetadataTags = {};
		const title = state.metaTitle.trim();
		const artist = state.metaArtist.trim();
		const album = state.metaAlbum.trim();
		const trackNumber = state.metaTrackNumber.trim();
		const year = state.metaYear.trim();
		const genre = state.metaGenre.trim();

		if (title) metadata.title = title;
		if (artist) metadata.artist = artist;
		if (album) metadata.album = album;
		if (trackNumber) metadata.trackNumber = trackNumber;
		if (year) metadata.year = year;
		if (genre) metadata.genre = genre;

		if (Object.keys(metadata).length > 0) {
			options.metadata = metadata;
		}
	}

	if (visibility.showEmbedThumbnail && state.embedThumbnail) {
		options.embedThumbnail = true;
		const resolvedCover = state.customCoverDataUrl ?? thumbnailUrl?.trim();
		if (resolvedCover) {
			options.thumbnailUrl = resolvedCover;
		}
	}

	if (visibility.showAudioQuality && state.audioQuality !== 320) {
		options.audioQuality = state.audioQuality;
	}

	if (visibility.showTrim) {
		const startTime = state.startTime.trim();
		const endTime = state.endTime.trim();
		if (startTime) options.startTime = startTime;
		if (endTime) options.endTime = endTime;
	}

	if (visibility.showAudioLanguage) {
		const audioLanguage = state.audioLanguage.trim();
		if (audioLanguage) options.audioLanguage = audioLanguage;
	}

	if (visibility.showRapidApiFlags) {
		if (state.addInfo) options.addInfo = true;
		if (state.allowExtendedDuration) options.allowExtendedDuration = true;
	}

	return Object.keys(options).length > 0 ? options : null;
}

export interface DownloadOptionsValidationErrors {
	metaTrackNumber?: string;
	metaYear?: string;
	startTime?: string;
	endTime?: string;
	audioLanguage?: string;
}

export function sanitizeTrackNumberInput(raw: string): string {
	const cleaned = raw.replace(/[^0-9/]/g, "");
	const firstSlash = cleaned.indexOf("/");
	if (firstSlash === -1) {
		return cleaned.slice(0, 4);
	}
	const track = cleaned.slice(0, firstSlash).slice(0, 4);
	const total = cleaned.slice(firstSlash + 1).replace(/\//g, "").slice(0, 4);
	return `${track}/${total}`;
}

export function sanitizeYearInput(raw: string): string {
	return raw.replace(/\D/g, "").slice(0, 4);
}

export function sanitizeTimestampInput(raw: string): string {
	const cleaned = raw.replace(/[^0-9:.]/g, "");
	let colonCount = 0;
	let dotCount = 0;
	let result = "";
	for (const ch of cleaned) {
		if (ch === ":") {
			if (colonCount >= 2 || dotCount > 0) continue;
			colonCount += 1;
		} else if (ch === ".") {
			if (dotCount >= 1) continue;
			dotCount += 1;
		}
		result += ch;
	}
	return result.slice(0, 12);
}

export function sanitizeLanguageInput(raw: string): string {
	return raw.replace(/[^a-zA-Z-]/g, "").slice(0, 8);
}

export function formatSecondsToTimestamp(totalSeconds: number): string {
	const safe = Math.max(0, Math.round(totalSeconds));
	const hours = Math.floor(safe / 3600);
	const minutes = Math.floor((safe % 3600) / 60);
	const seconds = safe % 60;
	if (hours > 0) {
		return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
	}
	return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function parseTimestampToSeconds(raw: string): number | null {
	const trimmed = raw.trim();
	if (!trimmed) return null;
	if (!/^\d+(:\d{1,2}){0,2}(\.\d+)?$/.test(trimmed)) {
		return null;
	}

	const parts = trimmed.split(":");
	if (parts.length === 1) {
		const secs = Number(parts[0]);
		return Number.isFinite(secs) && secs >= 0 ? secs : null;
	}
	if (parts.length === 2) {
		const mins = Number(parts[0]);
		const secs = Number(parts[1]);
		if (!Number.isInteger(mins) || !Number.isFinite(secs) || secs >= 60) {
			return null;
		}
		return mins * 60 + secs;
	}
	if (parts.length === 3) {
		const hours = Number(parts[0]);
		const mins = Number(parts[1]);
		const secs = Number(parts[2]);
		if (
			!Number.isInteger(hours) ||
			!Number.isInteger(mins) ||
			!Number.isFinite(secs) ||
			mins >= 60 ||
			secs >= 60
		) {
			return null;
		}
		return hours * 3600 + mins * 60 + secs;
	}
	return null;
}

export function validateDownloadOptionsState(
	state: DownloadOptionsFormState,
	visibility: DownloadOptionsVisibility = {
		showMetadata: true,
		showTrim: true,
		showAudioLanguage: true,
	},
): DownloadOptionsValidationErrors {
	const errors: DownloadOptionsValidationErrors = {};

	if (visibility.showMetadata) {
		const track = state.metaTrackNumber.trim();
		if (track) {
			const match = /^(\d{1,4})(?:\/(\d{1,4}))?$/.exec(track);
			if (!match) {
				errors.metaTrackNumber = "Usa un número (ej. 1 o 1/12).";
			} else {
				const num = Number(match[1]);
				const total = match[2] ? Number(match[2]) : null;
				if (num <= 0 || (total !== null && (total <= 0 || num > total))) {
					errors.metaTrackNumber = "El número de pista no es válido.";
				}
			}
		}

		const year = state.metaYear.trim();
		if (year) {
			const yearNum = Number(year);
			if (!/^\d{4}$/.test(year) || yearNum < 1900 || yearNum > 2100) {
				errors.metaYear = "Ingresa un año de 4 dígitos (1900–2100).";
			}
		}
	}

	if (visibility.showTrim) {
		const startRaw = state.startTime.trim();
		const endRaw = state.endTime.trim();
		const startSecs = startRaw ? parseTimestampToSeconds(startRaw) : null;
		const endSecs = endRaw ? parseTimestampToSeconds(endRaw) : null;

		if (startRaw && startSecs === null) {
			errors.startTime = "Usa segundos (45) o MM:SS (0:45).";
		}
		if (endRaw && endSecs === null) {
			errors.endTime = "Usa segundos (105) o MM:SS (1:45).";
		} else if (startSecs !== null && endSecs !== null && endSecs <= startSecs) {
			errors.endTime = "Debe ser mayor que el tiempo de inicio.";
		}
	}

	if (visibility.showAudioLanguage) {
		const lang = state.audioLanguage.trim();
		if (lang && !/^[a-zA-Z]{2,3}(-[a-zA-Z]{2,4})?$/.test(lang)) {
			errors.audioLanguage = "Código inválido (ej. es, en, pt-BR).";
		}
	}

	return errors;
}

export function hasDownloadOptionsErrors(
	errors: DownloadOptionsValidationErrors,
): boolean {
	return Object.keys(errors).length > 0;
}

export function countActiveDownloadOptions(
	state: DownloadOptionsFormState,
	customFilename: string,
	visibility: DownloadOptionsVisibility,
): number {
	let count = 0;
	if (customFilename.trim()) count += 1;
	if (visibility.showAudioQuality && state.audioQuality !== 320) count += 1;
	if (visibility.showTrim) {
		if (state.startTime.trim()) count += 1;
		if (state.endTime.trim()) count += 1;
	}
	if (visibility.showAudioLanguage && state.audioLanguage.trim()) count += 1;
	if (visibility.showRapidApiFlags) {
		if (state.addInfo) count += 1;
		if (state.allowExtendedDuration) count += 1;
	}
	if (visibility.showEmbedThumbnail && state.customCoverDataUrl) count += 1;
	if (visibility.showMetadata) {
		if (state.metaTitle.trim()) count += 1;
		if (state.metaArtist.trim()) count += 1;
		if (state.metaAlbum.trim()) count += 1;
		if (state.metaTrackNumber.trim()) count += 1;
		if (state.metaYear.trim()) count += 1;
		if (state.metaGenre.trim()) count += 1;
	}
	return count;
}

export type DownloadStage =
	| "idle"
	| "starting"
	| "converting"
	| "downloading"
	| "paused"
	| "completed"
	| "cancelled"
	| "error";

export interface DownloadProgressEvent {
	stage: Exclude<DownloadStage, "idle">;
	message: string;
	progress: number | null;
	downloadedBytes: number | null;
	totalBytes: number | null;
	filePath: string | null;
	fileName: string | null;
}

export interface DownloadState {
	stage: DownloadStage;
	message: string;
	progress: number | null;
	downloadedBytes: number | null;
	totalBytes: number | null;
	filePath: string | null;
	fileName: string | null;
	contentUri?: string | null;
	mimeType?: string | null;
	error: string | null;
}

export interface FormatOption {
	value: DownloadFormat;
	label: string;
	shortLabel: string;
	sublabel: string;
	extension: ".mp3" | ".mp4";
	kind: "audio" | "video";
}

export const FORMAT_OPTIONS: readonly FormatOption[] = [
	{
		value: "mp3",
		label: "Audio MP3",
		shortLabel: "MP3",
		sublabel: "Audio",
		extension: ".mp3",
		kind: "audio",
	},
	{
		value: "720",
		label: "Video 720p",
		shortLabel: "720p",
		sublabel: "HD",
		extension: ".mp4",
		kind: "video",
	},
	{
		value: "1080",
		label: "Video 1080p",
		shortLabel: "1080p",
		sublabel: "Full HD",
		extension: ".mp4",
		kind: "video",
	},
] as const;

function sublabelForResolution(height: number): string {
	if (height >= 2160) return "4K";
	if (height >= 1440) return "2K";
	if (height >= 1080) return "Full HD";
	if (height >= 720) return "HD";
	if (height >= 480) return "SD";
	return "Baja";
}

export function buildFormatOptionsFromResolutions(
	availableResolutions?: readonly number[] | null,
): FormatOption[] {
	const mp3Option = FORMAT_OPTIONS[0];
	if (!availableResolutions || availableResolutions.length === 0) {
		return [...FORMAT_OPTIONS];
	}

	// Keep unique sorted heights descending, capped to the 5 most useful resolutions
	const uniqueSorted = Array.from(
		new Set(
			availableResolutions.filter(
				(h) => Number.isFinite(h) && h >= 240 && h <= 4320,
			),
		),
	)
		.sort((a, b) => b - a)
		.slice(0, 5);

	if (uniqueSorted.length === 0) {
		return [...FORMAT_OPTIONS];
	}

	const videoOptions: FormatOption[] = uniqueSorted.map((height) => ({
		value: String(height),
		label: `Video ${height}p`,
		shortLabel: `${height}p`,
		sublabel: sublabelForResolution(height),
		extension: ".mp4",
		kind: "video",
	}));

	return [mp3Option, ...videoOptions];
}

export function resolveFormatOption(
	format: DownloadFormat,
	options: readonly FormatOption[] = FORMAT_OPTIONS,
): FormatOption {
	const found = options.find((opt) => opt.value === format);
	if (found) return found;
	if (format === "mp3") return FORMAT_OPTIONS[0];
	const num = Number(format);
	if (Number.isFinite(num) && num > 0) {
		return {
			value: format,
			label: `Video ${num}p`,
			shortLabel: `${num}p`,
			sublabel: sublabelForResolution(num),
			extension: ".mp4",
			kind: "video",
		};
	}
	return FORMAT_OPTIONS[2];
}

export const DOWNLOAD_PROGRESS_EVENT = "download-progress";
