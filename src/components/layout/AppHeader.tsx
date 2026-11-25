import { ThemeToggle } from "../theme";
import { Play } from "lucide-react";

export function AppHeader() {
	return (
		<header className="mx-auto flex w-full max-w-xl items-center justify-between gap-3">
			<div className="flex min-w-0 items-center gap-2.5">
				<div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary text-primary-content shadow-xs shadow-primary/25">
					<Play className="ml-0.5 h-4 w-4 fill-current" />
				</div>
				<h1 className="truncate text-base font-extrabold tracking-tight text-base-content sm:text-lg">
					YouTube Downloader
				</h1>
			</div>

			<ThemeToggle />
		</header>
	);
}
