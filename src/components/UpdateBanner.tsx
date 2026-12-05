import { checkForAppUpdate, installAppUpdate, isDesktopUpdaterSupported, type Update, } from "../utils/updater";
import { Download, Loader2, RefreshCw, X } from "lucide-react";
import { useEffect, useState } from "react";

export function UpdateBanner() {
	const [pendingUpdate, setPendingUpdate] = useState<Update | null>(null);
	const [dismissed, setDismissed] = useState(false);
	const [isInstalling, setIsInstalling] = useState(false);
	const [progress, setProgress] = useState<number | null>(null);
	const [error, setError] = useState<string | null>(null);

	useEffect(() => {
		if (!isDesktopUpdaterSupported()) return;

		let active = true;
		const timer = window.setTimeout(() => {
			checkForAppUpdate()
				.then((update) => {
					if (active && update) {
						setPendingUpdate(update);
					}
				})
				.catch(() => {
					// Silencioso al iniciar: si no hay red o aún no existe release, no molesta al usuario
				});
		}, 2000);

		return () => {
			active = false;
			window.clearTimeout(timer);
		};
	}, []);

	if (!pendingUpdate || dismissed) {
		return null;
	}

	async function handleInstall() {
		if (!pendingUpdate || isInstalling) return;
		setIsInstalling(true);
		setError(null);
		setProgress(0);
		try {
			await installAppUpdate(pendingUpdate, setProgress);
		} catch (err: unknown) {
			setError(
				typeof err === "string"
					? err
					: err instanceof Error
						? err.message
						: "No se pudo instalar la actualización.",
			);
			setIsInstalling(false);
		}
	}

	return (
		<div className="fixed right-4 bottom-20 z-50 w-[calc(100%-2rem)] max-w-sm rounded-2xl border border-primary/35 bg-base-200/95 p-3.5 shadow-xl backdrop-blur-md sm:bottom-24">
			<div className="flex items-start gap-3">
				<span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary/15 text-primary">
					<Download className="h-4 w-4" />
				</span>
				<div className="min-w-0 flex-1 space-y-1.5">
					<div className="flex items-start justify-between gap-2">
						<p className="text-xs font-bold text-base-content">
							Nueva versión disponible: v{pendingUpdate.version}
						</p>
						{!isInstalling && (
							<button
								type="button"
								onClick={() => setDismissed(true)}
								aria-label="Cerrar aviso de actualización"
								className="rounded-lg p-0.5 text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
							>
								<X className="h-3.5 w-3.5" />
							</button>
						)}
					</div>

					{error && <p className="text-[11px] text-error">{error}</p>}

					{isInstalling ? (
						<div className="space-y-1">
							<div className="flex items-center justify-between text-[11px] text-base-content/70">
								<span className="inline-flex items-center gap-1.5">
									<Loader2 className="h-3 w-3 animate-spin text-primary" />
									Descargando actualización...
								</span>
								{progress !== null && <span>{progress}%</span>}
							</div>
							<progress
								className="progress progress-primary h-1.5 w-full"
								value={progress ?? undefined}
								max={100}
							/>
						</div>
					) : (
						<div className="flex items-center gap-2 pt-0.5">
							<button
								type="button"
								onClick={handleInstall}
								className="inline-flex h-8 items-center gap-1.5 rounded-xl bg-primary px-3 text-[11px] font-bold text-primary-content transition-all hover:brightness-105"
							>
								<RefreshCw className="h-3 w-3" />
								<span>Actualizar y reiniciar</span>
							</button>
							<button
								type="button"
								onClick={() => setDismissed(true)}
								className="inline-flex h-8 items-center rounded-xl px-2.5 text-[11px] font-semibold text-base-content/65 transition-colors hover:bg-base-300/60"
							>
								Después
							</button>
						</div>
					)}
				</div>
			</div>
		</div>
	);
}
