export type DownloadFormat = "mp3" | "720" | "1080";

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

export const DOWNLOAD_PROGRESS_EVENT = "download-progress";
