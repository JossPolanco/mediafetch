import { DownloaderForm } from "../../components/downloader";
import { AppHeader } from "../../components/layout";

export function Home() {
	return (
		<main className="app-canvas flex min-h-dvh flex-col px-4 py-4 text-base-content sm:px-6 sm:py-6">
			<AppHeader />

			<div className="mx-auto mt-5 w-full max-w-xl pb-8 sm:mt-7">
				<DownloaderForm />
			</div>
		</main>
	);
}

export default Home;
