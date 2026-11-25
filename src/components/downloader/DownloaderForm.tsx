import { ClipboardPaste, Download, FileEdit, Link2, Loader2, X, } from "lucide-react";
import { DownloadStatus } from "./DownloadStatus";
import { FormatSelector } from "./FormatSelector";
import { type FormEvent, useState } from "react";
import { useDownloader } from "./useDownloader";
import { FORMAT_OPTIONS, type DownloadFormat } from "./types";

export function DownloaderForm() {
	const [url, setUrl] = useState<string>("");
	const [customFilename, setCustomFilename] = useState<string>("");
	const [format, setFormat] = useState<DownloadFormat>("mp3");

	const { state, isBusy, startDownload, resetStatus } = useDownloader();

	const selectedOption =
		FORMAT_OPTIONS.find((option) => option.value === format) ??
		FORMAT_OPTIONS[0];
	const extensionPreview = selectedOption.extension;

	const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
		event.preventDefault();
		await startDownload(url, format, customFilename);
	};

	const handlePasteUrl = async () => {
		try {
			const clipboardText = await navigator.clipboard.readText();
			if (clipboardText.trim()) {
				setUrl(clipboardText.trim());
			}
		} catch {
			// Algunos WebViews restringen lectura automática del portapapeles
		}
	};

	return (
		<div className="w-full rounded-3xl border border-base-300/90 bg-base-200 p-5 shadow-sm sm:p-7">
			<form onSubmit={handleSubmit} className="space-y-5" noValidate>
				{/* URL Input */}
				<div className="space-y-1.5">
					<label
						htmlFor="youtube-url"
						className="text-xs font-semibold uppercase tracking-wider text-base-content/70"
					>
						Enlace de YouTube
					</label>
					<div className="flex items-center gap-2">
						<label className="input input-bordered flex w-full items-center gap-2 rounded-xl bg-base-100/70 focus-within:border-primary">
							<Link2 className="h-4 w-4 shrink-0 text-base-content/50" />
							<input
								id="youtube-url"
								type="url"
								inputMode="url"
								autoComplete="off"
								placeholder="https://www.youtube.com/watch?v=..."
								value={url}
								disabled={isBusy}
								onChange={(e) => setUrl(e.target.value)}
								className="w-full min-w-0 text-sm"
							/>
							{url.length > 0 && !isBusy && (
								<button
									type="button"
									onClick={() => setUrl("")}
									aria-label="Limpiar enlace"
									className="btn btn-ghost btn-xs btn-circle"
								>
									<X className="h-3.5 w-3.5" />
								</button>
							)}
						</label>

						<button
							type="button"
							onClick={handlePasteUrl}
							disabled={isBusy}
							title="Pegar desde el portapapeles"
							aria-label="Pegar enlace desde el portapapeles"
							className="btn btn-outline btn-square shrink-0 rounded-xl border-base-300"
						>
							<ClipboardPaste className="h-4 w-4" />
						</button>
					</div>
				</div>

				{/* Manual Filename Input */}
				<div className="space-y-1.5">
					<div className="flex flex-wrap items-center justify-between gap-1">
						<label
							htmlFor="custom-filename"
							className="text-xs font-semibold uppercase tracking-wider text-base-content/70"
						>
							Nombre del archivo{" "}
							<span className="font-normal normal-case opacity-65">
								(opcional)
							</span>
						</label>
						<span className="text-[11px] text-base-content/55">
							Se guardará como{" "}
							<code className="font-mono font-semibold text-primary">
								{extensionPreview}
							</code>
						</span>
					</div>

					<label className="input input-bordered flex w-full items-center gap-2 rounded-xl bg-base-100/70 focus-within:border-primary">
						<FileEdit className="h-4 w-4 shrink-0 text-base-content/50" />
						<input
							id="custom-filename"
							type="text"
							autoComplete="off"
							maxLength={120}
							placeholder="Ej. Mi canción favorita (si se deja vacío usa el título)"
							value={customFilename}
							disabled={isBusy}
							onChange={(e) => setCustomFilename(e.target.value)}
							className="w-full min-w-0 text-sm"
						/>
						<span className="badge badge-ghost badge-sm shrink-0 font-mono">
							{extensionPreview}
						</span>
					</label>
				</div>

				{/* Format Selector */}
				<FormatSelector
					value={format}
					disabled={isBusy}
					onChange={setFormat}
				/>

				{/* Submit Button */}
				<button
					type="submit"
					disabled={isBusy || url.trim().length === 0}
					className="btn btn-primary btn-lg w-full gap-2 rounded-2xl text-sm font-bold shadow-xs sm:text-base"
				>
					{isBusy ? (
						<>
							<Loader2 className="h-5 w-5 animate-spin" />
							Procesando descarga...
						</>
					) : (
						<>
							<Download className="h-5 w-5" />
							Descargar {selectedOption.label}
						</>
					)}
				</button>

				{/* Live Status & Progress */}
				<DownloadStatus state={state} onDismiss={resetStatus} />
			</form>
		</div>
	);
}
