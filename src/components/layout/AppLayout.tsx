import { consumeAndroidSharedUrl } from "../downloader/androidBridge";
import { isValidYouTubeUrl } from "../downloader/youtubeUtils";
import { Outlet, useNavigate } from "react-router-dom";
import { AppHeader } from "./AppHeader";
import { useEffect } from "react";
import Dockbar from "../Dockbar";

export function AppLayout() {
	const navigate = useNavigate();

	useEffect(() => {
		const routeSharedUrl = (rawUrl: string) => {
			const cleanUrl = rawUrl.trim();
			if (!cleanUrl) return;
			const targetPath = isValidYouTubeUrl(cleanUrl) ? "/" : "/web";
			navigate(targetPath, {
				replace: false,
				state: { sharedUrl: cleanUrl, sharedAt: Date.now() },
			});
		};

		// Cold start: consume any URL shared from Android before WebView mounted
		const pending = consumeAndroidSharedUrl();
		if (pending) {
			routeSharedUrl(pending);
		}

		// Warm start: listen for new Android Share Intents while app is open
		const handleShareEvent = (event: Event) => {
			const detail = (event as CustomEvent<{ url?: string }>).detail;
			if (detail?.url) {
				routeSharedUrl(detail.url);
			}
		};

		window.addEventListener("android-share-url", handleShareEvent);
		return () => {
			window.removeEventListener("android-share-url", handleShareEvent);
		};
	}, [navigate]);

	return (
		<Dockbar>
			<main className="app-canvas flex min-h-dvh flex-col px-4 py-4 text-base-content sm:px-6 sm:py-6">
				<AppHeader />

				<div className="mx-auto mt-5 w-full max-w-xl pb-24 sm:mt-7">
					<Outlet />
				</div>
			</main>
		</Dockbar>
	);
}
