import { AlertCircle, Check, Clock, Eye, EyeOff, History, KeyRound, Loader2, Lock, Palette, Save, ShieldCheck, Trash2, } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { ThemeToggle } from "../../components/theme";
import { invoke } from "@tauri-apps/api/core";
import { m } from "motion/react";

interface AppSettingsView {
	theme: string;
	youtubeApiKey: string;
	webApiKey: string;
	hasBundledYoutubeKey: boolean;
	hasBundledWebKey: boolean;
}

export function SettingsPage() {
	const [youtubeKey, setYoutubeKey] = useState<string>("");
	const [webKey, setWebKey] = useState<string>("");
	const [hasBundledYoutube, setHasBundledYoutube] = useState<boolean>(false);
	const [hasBundledWeb, setHasBundledWeb] = useState<boolean>(false);
	const [showYoutubeKey, setShowYoutubeKey] = useState<boolean>(false);
	const [showWebKey, setShowWebKey] = useState<boolean>(false);
	const [isLoading, setIsLoading] = useState<boolean>(true);
	const [isSaving, setIsSaving] = useState<boolean>(false);
	const [saveStatus, setSaveStatus] = useState<"idle" | "saved" | "error">(
		"idle",
	);
	const [errorMessage, setErrorMessage] = useState<string | null>(null);

	useEffect(() => {
		let mounted = true;
		invoke<AppSettingsView>("get_app_settings")
			.then((data) => {
				if (!mounted) return;
				setYoutubeKey(data.youtubeApiKey ?? "");
				setWebKey(data.webApiKey ?? "");
				setHasBundledYoutube(Boolean(data.hasBundledYoutubeKey));
				setHasBundledWeb(Boolean(data.hasBundledWebKey));
			})
			.catch((err: unknown) => {
				if (!mounted) return;
				setErrorMessage(
					typeof err === "string"
						? err
						: "No se pudo cargar la configuración local.",
				);
			})
			.finally(() => {
				if (mounted) {
					setIsLoading(false);
				}
			});

		return () => {
			mounted = false;
		};
	}, []);

	const handleSaveKeys = async (event: FormEvent<HTMLFormElement>) => {
		event.preventDefault();
		setIsSaving(true);
		setSaveStatus("idle");
		setErrorMessage(null);

		try {
			const updated = await invoke<AppSettingsView>("save_app_settings", {
				payload: {
					youtubeApiKey: youtubeKey.trim(),
					webApiKey: webKey.trim(),
				},
			});
			setYoutubeKey(updated.youtubeApiKey ?? "");
			setWebKey(updated.webApiKey ?? "");
			setSaveStatus("saved");
			window.setTimeout(() => setSaveStatus("idle"), 2200);
		} catch (err: unknown) {
			setSaveStatus("error");
			setErrorMessage(
				typeof err === "string"
					? err
					: err instanceof Error
						? err.message
						: "No se pudieron guardar las API Keys.",
			);
		} finally {
			setIsSaving(false);
		}
	};

	const handleClearManualKeys = async () => {
		setIsSaving(true);
		setSaveStatus("idle");
		setErrorMessage(null);

		try {
			await invoke<AppSettingsView>("save_app_settings", {
				payload: {
					youtubeApiKey: "",
					webApiKey: "",
				},
			});
			setYoutubeKey("");
			setWebKey("");
			setSaveStatus("saved");
			window.setTimeout(() => setSaveStatus("idle"), 2000);
		} catch (err: unknown) {
			setSaveStatus("error");
			setErrorMessage(
				typeof err === "string"
					? err
					: "No se pudieron limpiar las claves manuales.",
			);
		} finally {
			setIsSaving(false);
		}
	};

	const bothBundled = hasBundledYoutube && hasBundledWeb;
	const hasAnyManualKey = youtubeKey.trim().length > 0 || webKey.trim().length > 0;

	return (
		<m.div
			initial={{ opacity: 0, y: 8 }}
			animate={{ opacity: 1, y: 0 }}
			transition={{ duration: 0.2, ease: "easeOut" }}
			className="w-full space-y-4 will-change-transform"
		>
			{/* 1. Tarjeta de Apariencia */}
			<section className="surface-card rounded-3xl p-4 sm:p-5">
				<div className="flex flex-wrap items-center justify-between gap-3">
					<div className="flex min-w-0 items-center gap-3">
						<span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-primary/12 text-primary">
							<Palette className="h-5 w-5" />
						</span>
						<div className="min-w-0">
							<h2 className="text-sm font-bold text-base-content sm:text-[15px]">
								Apariencia
							</h2>
							<p className="text-xs text-base-content/55">
								Elige el tema visual de la aplicación
							</p>
						</div>
					</div>

					<ThemeToggle />
				</div>
			</section>

			{/* 2. Tarjeta de API Keys de RapidAPI */}
			<section className="surface-card space-y-4 rounded-3xl p-4 sm:p-5">
				<div className="flex items-start justify-between gap-3">
					<div className="flex min-w-0 items-center gap-3">
						<span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-primary/12 text-primary">
							<KeyRound className="h-5 w-5" />
						</span>
						<div className="min-w-0">
							<h2 className="text-sm font-bold text-base-content sm:text-[15px]">
								Claves de RapidAPI
							</h2>
							<p className="text-xs text-base-content/55">
								Usadas en Android y como respaldo en PC cuando no existen en la
								build
							</p>
						</div>
					</div>
				</div>

				{bothBundled && (
					<div className="flex items-start gap-2.5 rounded-2xl border border-success/35 bg-success/10 px-3.5 py-2.5 text-xs text-success">
						<ShieldCheck className="mt-0.5 h-4 w-4 shrink-0" />
						<div className="space-y-0.5">
							<p className="font-semibold">
								Claves integradas activas en esta compilación
							</p>
							<p className="text-[11px] opacity-85">
								Esta build ya incluye las API Keys empaquetadas desde{" "}
								<code className="font-mono">.env</code> y se usan con prioridad
								sin exponerse en pantalla.
							</p>
						</div>
					</div>
				)}

				{isLoading ? (
					<div className="flex items-center gap-2 py-4 text-xs text-base-content/60">
						<Loader2 className="h-4 w-4 animate-spin text-primary" />
						<span>Cargando configuración local...</span>
					</div>
				) : (
					<form onSubmit={handleSaveKeys} className="space-y-3.5">
						{/* Campo 1: YouTube RapidAPI Key */}
						<div className="space-y-1.5">
							<div className="flex flex-wrap items-center justify-between gap-2">
								<label
									htmlFor="settings-youtube-api-key"
									className="text-xs font-semibold text-base-content/85"
								>
									YouTube RapidAPI Key
								</label>
								{hasBundledYoutube ? (
									<span className="inline-flex items-center gap-1 rounded-lg bg-success/15 px-2 py-0.5 text-[10px] font-semibold text-success">
										<Lock className="h-3 w-3" />
										Integrada en build
									</span>
								) : youtubeKey.trim() ? (
									<span className="rounded-lg bg-primary/15 px-2 py-0.5 text-[10px] font-semibold text-primary">
										Guardada localmente
									</span>
								) : (
									<span className="rounded-lg bg-warning/15 px-2 py-0.5 text-[10px] font-semibold text-warning">
										Sin configurar
									</span>
								)}
							</div>
							<p className="text-[11px] text-base-content/50">
								Para{" "}
								<code className="font-mono">
									youtube-info-download-api.p.rapidapi.com
								</code>
							</p>
							<div className="group flex h-11 w-full items-center gap-2 rounded-xl border border-base-300 bg-base-200 px-3 transition-colors focus-within:border-primary">
								<KeyRound className="h-4 w-4 shrink-0 text-base-content/45 group-focus-within:text-primary" />
								<input
									id="settings-youtube-api-key"
									type={showYoutubeKey ? "text" : "password"}
									autoComplete="off"
									disabled={hasBundledYoutube || isSaving}
									placeholder={
										hasBundledYoutube
											? "Clave integrada en esta build (protegida)"
											: "Pega tu x-rapidapi-key de YouTube..."
									}
									value={hasBundledYoutube ? "" : youtubeKey}
									onChange={(e) => setYoutubeKey(e.target.value)}
									className="h-full w-full min-w-0 bg-transparent font-mono text-xs text-base-content placeholder:font-sans placeholder:text-base-content/40 focus:outline-none disabled:cursor-not-allowed sm:text-sm"
								/>
								{!hasBundledYoutube && (
									<button
										type="button"
										onClick={() => setShowYoutubeKey((prev) => !prev)}
										aria-label={
											showYoutubeKey ? "Ocultar clave" : "Mostrar clave"
										}
										className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
									>
										{showYoutubeKey ? (
											<EyeOff className="h-4 w-4" />
										) : (
											<Eye className="h-4 w-4" />
										)}
									</button>
								)}
							</div>
						</div>

						{/* Campo 2: Web RapidAPI Key */}
						<div className="space-y-1.5">
							<div className="flex flex-wrap items-center justify-between gap-2">
								<label
									htmlFor="settings-web-api-key"
									className="text-xs font-semibold text-base-content/85"
								>
									Web RapidAPI Key
								</label>
								{hasBundledWeb ? (
									<span className="inline-flex items-center gap-1 rounded-lg bg-success/15 px-2 py-0.5 text-[10px] font-semibold text-success">
										<Lock className="h-3 w-3" />
										Integrada en build
									</span>
								) : webKey.trim() ? (
									<span className="rounded-lg bg-primary/15 px-2 py-0.5 text-[10px] font-semibold text-primary">
										Guardada localmente
									</span>
								) : (
									<span className="rounded-lg bg-warning/15 px-2 py-0.5 text-[10px] font-semibold text-warning">
										Sin configurar
									</span>
								)}
							</div>
							<p className="text-[11px] text-base-content/50">
								Para{" "}
								<code className="font-mono">
									instagram-tiktok-youtube-downloader.p.rapidapi.com
								</code>
							</p>
							<div className="group flex h-11 w-full items-center gap-2 rounded-xl border border-base-300 bg-base-200 px-3 transition-colors focus-within:border-primary">
								<KeyRound className="h-4 w-4 shrink-0 text-base-content/45 group-focus-within:text-primary" />
								<input
									id="settings-web-api-key"
									type={showWebKey ? "text" : "password"}
									autoComplete="off"
									disabled={hasBundledWeb || isSaving}
									placeholder={
										hasBundledWeb
											? "Clave integrada en esta build (protegida)"
											: "Pega tu x-rapidapi-key de Web Downloader..."
									}
									value={hasBundledWeb ? "" : webKey}
									onChange={(e) => setWebKey(e.target.value)}
									className="h-full w-full min-w-0 bg-transparent font-mono text-xs text-base-content placeholder:font-sans placeholder:text-base-content/40 focus:outline-none disabled:cursor-not-allowed sm:text-sm"
								/>
								{!hasBundledWeb && (
									<button
										type="button"
										onClick={() => setShowWebKey((prev) => !prev)}
										aria-label={showWebKey ? "Ocultar clave" : "Mostrar clave"}
										className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-base-content/50 transition-colors hover:bg-base-300/70 hover:text-base-content"
									>
										{showWebKey ? (
											<EyeOff className="h-4 w-4" />
										) : (
											<Eye className="h-4 w-4" />
										)}
									</button>
								)}
							</div>
						</div>

						{errorMessage && (
							<p className="flex items-center gap-1.5 text-xs font-medium text-error">
								<AlertCircle className="h-4 w-4 shrink-0" />
								<span>{errorMessage}</span>
							</p>
						)}

						{!bothBundled && (
							<div className="flex flex-wrap items-center gap-2 pt-1">
								<button
									type="submit"
									disabled={isSaving}
									className="inline-flex h-11 flex-1 items-center justify-center gap-2 rounded-2xl bg-primary px-4 text-xs font-bold text-primary-content shadow-sm transition-all hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-55 sm:text-sm"
								>
									{isSaving ? (
										<>
											<Loader2 className="h-4 w-4 animate-spin" />
											<span>Guardando...</span>
										</>
									) : saveStatus === "saved" ? (
										<>
											<Check className="h-4 w-4" />
											<span>Guardado en settings.json</span>
										</>
									) : (
										<>
											<Save className="h-4 w-4" />
											<span>Guardar claves</span>
										</>
									)}
								</button>

								{hasAnyManualKey && (
									<button
										type="button"
										disabled={isSaving}
										onClick={handleClearManualKeys}
										title="Limpiar claves guardadas"
										aria-label="Limpiar claves guardadas"
										className="inline-flex h-11 items-center justify-center gap-1.5 rounded-2xl border border-base-300/90 bg-base-100/80 px-3.5 text-xs font-semibold text-base-content/70 transition-colors hover:border-error/40 hover:text-error disabled:opacity-50"
									>
										<Trash2 className="h-4 w-4" />
										<span>Limpiar</span>
									</button>
								)}
							</div>
						)}
					</form>
				)}
			</section>

			{/* 3. Tarjeta futura: Historial de descargas */}
			<section className="surface-card rounded-3xl p-4 opacity-80 sm:p-5">
				<div className="flex items-center justify-between gap-3">
					<div className="flex min-w-0 items-center gap-3">
						<span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-base-300/70 text-base-content/70">
							<History className="h-5 w-5" />
						</span>
						<div className="min-w-0">
							<h2 className="text-sm font-bold text-base-content sm:text-[15px]">
								Historial de descargas
							</h2>
							<p className="text-xs text-base-content/55">
								Consulta, abre o vuelve a descargar tus archivos anteriores
							</p>
						</div>
					</div>

					<span className="inline-flex shrink-0 items-center gap-1 rounded-xl bg-base-300/75 px-2.5 py-1 text-[11px] font-semibold text-base-content/65">
						<Clock className="h-3 w-3" />
						<span>Próximamente</span>
					</span>
				</div>
			</section>
		</m.div>
	);
}

export default SettingsPage;
