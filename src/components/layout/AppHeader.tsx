import { Globe, Play, Settings } from "lucide-react";
import { useLocation } from "react-router-dom";

export function AppHeader() {
	const { pathname } = useLocation();
	const isSettings = pathname.startsWith("/settings");
	const isWebDownloader = pathname.startsWith("/web");

	const title = isSettings
		? "Configuración"
		: isWebDownloader
			? "Web Downloader"
			: "YouTube Downloader";

	return (
		<header className="mx-auto flex w-full max-w-xl items-center justify-between gap-2">
			<div className="flex min-w-0 items-center gap-2">
				<div className="flex h-8.5 w-8.5 shrink-0 items-center justify-center rounded-xl bg-primary text-primary-content shadow-xs shadow-primary/25 sm:h-9 sm:w-9">
					{isSettings ? (
						<Settings className="h-4 w-4" />
					) : isWebDownloader ? (
						<Globe className="h-4 w-4" />
					) : (
						<Play className="ml-0.5 h-4 w-4 fill-current" />
					)}
				</div>
				<h1 className="truncate text-[15px] font-extrabold tracking-tight text-base-content sm:text-lg">
					{title}
				</h1>
			</div>
		</header>
	);
}
