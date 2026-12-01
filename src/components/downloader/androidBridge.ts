export interface AndroidExportResult {
	ok: boolean;
	path?: string;
	fileName?: string;
	contentUri?: string;
	mimeType?: string;
	error?: string;
}

export interface AndroidDownloadsBridge {
	saveToPublicDownloads: (
		sourcePath: string,
		fileName: string,
		mimeType: string,
	) => string;
	consumePendingSharedUrl?: () => string;
	openFile?: (contentUri: string, mimeType: string) => boolean;
	shareFile?: (
		contentUri: string,
		mimeType: string,
		fileName: string,
	) => boolean;
	updateDownloadNotification?: (
		title: string,
		message: string,
		progress: number,
		indeterminate: boolean,
	) => void;
	stopDownloadNotification?: (
		completedTitle: string,
		completedMessage: string,
	) => void;
}

declare global {
	interface Window {
		AndroidDownloads?: AndroidDownloadsBridge;
	}
}

export function getAndroidBridge(): AndroidDownloadsBridge | undefined {
	if (typeof window === "undefined") return undefined;
	return window.AndroidDownloads;
}

export function consumeAndroidSharedUrl(): string | null {
	try {
		const raw = getAndroidBridge()?.consumePendingSharedUrl?.() ?? "";
		const trimmed = raw.trim();
		return trimmed.length > 0 ? trimmed : null;
	} catch {
		return null;
	}
}

export function updateAndroidForegroundNotification(
	title: string,
	message: string,
	progress: number | null,
): void {
	try {
		const bridge = getAndroidBridge();
		if (!bridge?.updateDownloadNotification) return;
		const indeterminate = progress === null || !Number.isFinite(progress);
		const pct = indeterminate
			? -1
			: Math.max(0, Math.min(100, Math.round(progress)));
		bridge.updateDownloadNotification(title, message, pct, indeterminate);
	} catch {
		// Ignore bridge errors on unsupported environments
	}
}

export function stopAndroidForegroundNotification(
	completedTitle = "",
	completedMessage = "",
): void {
	try {
		getAndroidBridge()?.stopDownloadNotification?.(
			completedTitle,
			completedMessage,
		);
	} catch {
		// Ignore bridge errors on unsupported environments
	}
}

export function openAndroidFile(
	contentUri: string,
	mimeType?: string | null,
): boolean {
	try {
		return (
			getAndroidBridge()?.openFile?.(contentUri, mimeType ?? "*/*") ?? false
		);
	} catch {
		return false;
	}
}

export function shareAndroidFile(
	contentUri: string,
	mimeType?: string | null,
	fileName?: string | null,
): boolean {
	try {
		return (
			getAndroidBridge()?.shareFile?.(
				contentUri,
				mimeType ?? "*/*",
				fileName ?? "",
			) ?? false
		);
	} catch {
		return false;
	}
}
