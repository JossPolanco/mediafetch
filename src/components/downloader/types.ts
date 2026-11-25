export type DownloadFormat = "mp3" | "720" | "1080";

export type DownloadStage =
  | "idle"
  | "starting"
  | "converting"
  | "downloading"
  | "completed"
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
  description: string;
  extension: ".mp3" | ".mp4";
  kind: "audio" | "video";
}

export const FORMAT_OPTIONS: readonly FormatOption[] = [
  {
    value: "mp3",
    label: "Audio MP3",
    description: "Solo audio de alta calidad",
    extension: ".mp3",
    kind: "audio",
  },
  {
    value: "720",
    label: "Video 720p",
    description: "HD compatible en PC y móvil",
    extension: ".mp4",
    kind: "video",
  },
  {
    value: "1080",
    label: "Video 1080p",
    description: "Full HD en MP4",
    extension: ".mp4",
    kind: "video",
  },
] as const;

export const DOWNLOAD_PROGRESS_EVENT = "download-progress";
