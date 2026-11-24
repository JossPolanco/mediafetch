import { DownloaderForm } from "../../components/downloader";
import { Play } from "lucide-react";

export function Home() {
	return (
		<main className="min-h-dvh bg-base-100 text-base-content px-4 py-6 sm:px-6 sm:py-10 flex flex-col items-center justify-center">
			<div className="w-full max-w-2xl space-y-5 sm:space-y-6">
				<header className="flex flex-col items-center text-center space-y-2.5">
					<div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-primary/10 text-primary shadow-xs">
						<Play className="h-7 w-7 fill-current" />
					</div>
					<div className="space-y-1">
						<h1 className="text-2xl font-black tracking-tight text-base-content sm:text-3xl">
							YouTube Downloader
						</h1>
						<p className="text-xs text-base-content/65 sm:text-sm max-w-md">
							Descarga audio MP3 o video MP4 directo a tu carpeta de Descargas
							con streaming nativo en Rust.
						</p>
					</div>
				</header>

				<DownloaderForm />
			</div>
		</main>
	);
}

export default Home;
