import { ThemeToggle } from "../theme";
import { Play } from "lucide-react";

export function AppHeader() {
	return (
		<header className="mx-auto flex w-full max-w-xl items-center justify-between gap-2">
			<div className="flex min-w-0 items-center gap-2">
				<div className="flex h-8.5 w-8.5 shrink-0 items-center justify-center rounded-xl bg-primary text-primary-content shadow-xs shadow-primary/25 sm:h-9 sm:w-9">
					<Play className="ml-0.5 h-4 w-4 fill-current" />
				</div>
				<h1 className="truncate text-[15px] font-extrabold tracking-tight text-base-content sm:text-lg">
					YouTube Downloader
				</h1>
			</div>

			<ThemeToggle />
		</header>
	);
}
