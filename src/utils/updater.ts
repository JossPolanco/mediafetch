import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";

export type { Update };

export function isDesktopUpdaterSupported(): boolean {
	if (typeof navigator === "undefined") return false;
	return !/Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
}

export async function getCurrentAppVersion(): Promise<string | null> {
	try {
		return await getVersion();
	} catch {
		return null;
	}
}

export async function checkForAppUpdate(): Promise<Update | null> {
	if (!isDesktopUpdaterSupported()) return null;
	return await check();
}

export async function installAppUpdate(
	update: Update,
	onProgress?: (percent: number | null) => void,
): Promise<void> {
	let downloaded = 0;
	let totalLength = 0;

	await update.downloadAndInstall((event) => {
		if (event.event === "Started") {
			totalLength = event.data.contentLength ?? 0;
			downloaded = 0;
			onProgress?.(totalLength > 0 ? 0 : null);
		} else if (event.event === "Progress") {
			downloaded += event.data.chunkLength;
			if (totalLength > 0) {
				const pct = Math.min(100, Math.round((downloaded / totalLength) * 100));
				onProgress?.(pct);
			} else {
				onProgress?.(null);
			}
		} else if (event.event === "Finished") {
			onProgress?.(100);
		}
	});

	await relaunch();
}
