import { AlertTriangle, Calendar, ChevronDown, Disc3, FileEdit, Gauge, Hash, Info, Languages, Music2, Play, RotateCcw, Scissors, SlidersHorizontal, Square, Tags, Timer, Type, User, X, } from "lucide-react";
import { countActiveDownloadOptions, hasDownloadOptionsErrors, INITIAL_DOWNLOAD_OPTIONS_STATE, MP3_BITRATE_OPTIONS, sanitizeLanguageInput, sanitizeTimestampInput, sanitizeTrackNumberInput, sanitizeYearInput, validateDownloadOptionsState, type DownloadOptionsFormState, type Mp3BitrateOption, } from "./types";
import type { HTMLAttributes, ReactNode } from "react";
import { m } from "motion/react";

interface OptionSectionProps {
	icon: ReactNode;
	title: string;
	description?: string;
	children: ReactNode;
}

function OptionSection({ icon, title, description, children, }: OptionSectionProps) {
	return (
		<section className="space-y-2.5 rounded-xl border border-base-300/65 bg-base-100/50 p-3">
			<div className="flex items-center justify-between gap-2">
				<h3 className="inline-flex items-center gap-1.5 text-[11px] font-bold tracking-wide text-base-content/80 uppercase">
					<span className="text-primary">{icon}</span>
					<span>{title}</span>
				</h3>
				{description && (
					<span className="text-[11px] text-base-content/45">
						{description}
					</span>
				)}
			</div>
			{children}
		</section>
	);
}

interface IconTextFieldProps {
	id: string;
	label: string;
	icon: ReactNode;
	value: string;
	placeholder: string;
	disabled: boolean;
	tabIndex: number;
	maxLength?: number;
	inputMode?: HTMLAttributes<HTMLInputElement>["inputMode"];
	error?: string;
	suffix?: string;
	onChange: (value: string) => void;
}

function IconTextField({
	id,
	label,
	icon,
	value,
	placeholder,
	disabled,
	tabIndex,
	maxLength = 120,
	inputMode,
	error,
	suffix,
	onChange,
}: IconTextFieldProps) {
	const hasValue = value.trim().length > 0;
	const hasError = Boolean(error);

	return (
		<div className="space-y-1">
			<label
				htmlFor={id}
				className="block text-[11px] font-medium text-base-content/70"
			>
				{label}
			</label>
			<label
				className={`group flex h-10 w-full items-center gap-2 rounded-xl border bg-base-200 px-3 transition-colors ${
					hasError
						? "border-warning/80 focus-within:border-warning"
						: "border-base-300 focus-within:border-primary"
				}`}
			>
				<span
					className={`shrink-0 transition-colors ${
						hasError
							? "text-warning"
							: "text-base-content/45 group-focus-within:text-primary"
					}`}
				>
					{icon}
				</span>
				<input
					id={id}
					type="text"
					inputMode={inputMode}
					autoComplete="off"
					maxLength={maxLength}
					tabIndex={tabIndex}
					aria-invalid={hasError}
					placeholder={placeholder}
					value={value}
					disabled={disabled}
					onChange={(e) => onChange(e.target.value)}
					className="h-full w-full min-w-0 bg-transparent text-xs text-base-content placeholder:text-base-content/40 focus:outline-none disabled:cursor-not-allowed sm:text-sm"
				/>
				{hasValue && !disabled && (
					<button
						type="button"
						tabIndex={tabIndex}
						onClick={() => onChange("")}
						aria-label={`Limpiar ${label.toLowerCase()}`}
						className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-base-content/50 hover:bg-base-300/70 hover:text-base-content"
					>
						<X className="h-3 w-3" />
					</button>
				)}
				{suffix && (
					<span className="shrink-0 font-mono text-xs font-semibold text-primary">
						{suffix}
					</span>
				)}
			</label>
			{error && (
				<p className="flex items-center gap-1 px-0.5 text-[11px] font-medium text-warning">
					<AlertTriangle className="h-3 w-3 shrink-0" />
					<span>{error}</span>
				</p>
			)}
		</div>
	);
}

interface OptionToggleRowProps {
	id: string;
	icon: ReactNode;
	label: string;
	description: string;
	checked: boolean;
	disabled: boolean;
	tabIndex: number;
	onChange: (checked: boolean) => void;
}

function OptionToggleRow({
	id,
	icon,
	label,
	description,
	checked,
	disabled,
	tabIndex,
	onChange,
}: OptionToggleRowProps) {
	return (
		<label
			htmlFor={id}
			className={`flex items-center justify-between gap-3 rounded-xl border border-base-300/75 bg-base-200/75 px-3 py-2 transition-colors ${disabled
				? "cursor-not-allowed opacity-55"
				: "cursor-pointer hover:border-primary/40"
				}`}
		>
			<div className="flex min-w-0 items-center gap-2.5">
				<span className="shrink-0 text-primary">{icon}</span>
				<div className="min-w-0">
					<p className="truncate text-xs font-semibold text-base-content">
						{label}
					</p>
					<p className="truncate text-[11px] text-base-content/55">
						{description}
					</p>
				</div>
			</div>
			<input
				id={id}
				type="checkbox"
				tabIndex={tabIndex}
				disabled={disabled}
				checked={checked}
				onChange={(e) => onChange(e.target.checked)}
				className="toggle toggle-primary toggle-sm shrink-0"
			/>
		</label>
	);
}

export interface DownloadOptionsPanelProps {
	idPrefix: string;
	isOpen: boolean;
	disabled: boolean;
	extensionPreview: string;
	customFilename: string;
	options: DownloadOptionsFormState;
	showAudioQuality?: boolean;
	showRapidApiFlags?: boolean;
	onToggleOpen: () => void;
	onCustomFilenameChange: (value: string) => void;
	onOptionsChange: (next: DownloadOptionsFormState) => void;
}

export function DownloadOptionsPanel({
	idPrefix,
	isOpen,
	disabled,
	extensionPreview,
	customFilename,
	options,
	showAudioQuality = false,
	showRapidApiFlags = true,
	onToggleOpen,
	onCustomFilenameChange,
	onOptionsChange,
}: DownloadOptionsPanelProps) {
	const tabIndex = isOpen ? 0 : -1;
	const errors = validateDownloadOptionsState(options);
	const hasErrors = hasDownloadOptionsErrors(errors);
	const activeCount = countActiveDownloadOptions(
		options,
		customFilename,
		showAudioQuality,
	);
	const hasOnlyFilename =
		activeCount === 1 && customFilename.trim().length > 0;

	const updateField = <K extends keyof DownloadOptionsFormState>(
		key: K,
		value: DownloadOptionsFormState[K],
	) => {
		onOptionsChange({
			...options,
			[key]: value,
		});
	};

	const handleResetAll = () => {
		onCustomFilenameChange("");
		onOptionsChange({ ...INITIAL_DOWNLOAD_OPTIONS_STATE });
	};

	const panelId = `${idPrefix}-options-panel`;

	return (
		<div className="rounded-2xl border border-base-300/75 bg-base-100/55">
			<button
				type="button"
				disabled={disabled}
				aria-expanded={isOpen}
				aria-controls={panelId}
				onClick={onToggleOpen}
				className="flex h-11 w-full items-center justify-between gap-3 px-3.5 text-left text-xs font-semibold text-base-content/80 transition-colors hover:text-base-content disabled:cursor-not-allowed disabled:opacity-50"
			>
				<span className="flex items-center gap-2">
					<SlidersHorizontal className="h-3.5 w-3.5 text-primary" />
					<span>Opciones</span>
				</span>

				<span className="flex min-w-0 items-center gap-2">
					{hasErrors ? (
						<span className="inline-flex items-center gap-1 rounded-lg bg-warning/15 px-2 py-0.5 text-[11px] font-semibold text-warning">
							<AlertTriangle className="h-3 w-3" />
							<span>Revisar formato</span>
						</span>
					) : hasOnlyFilename ? (
						<span className="max-w-36 truncate rounded-lg bg-primary/12 px-2 py-0.5 font-mono text-[11px] font-semibold text-primary">
							{customFilename.trim()}
							{extensionPreview}
						</span>
					) : activeCount > 0 ? (
						<span className="rounded-lg bg-primary/12 px-2 py-0.5 text-[11px] font-semibold text-primary">
							{activeCount === 1
								? "1 personalizada"
								: `${activeCount} personalizadas`}
						</span>
					) : (
						<span className="text-[11px] font-medium text-base-content/45">
							Automático
						</span>
					)}

					<m.span
						aria-hidden="true"
						initial={false}
						animate={{ rotate: isOpen ? 180 : 0 }}
						transition={{ duration: 0.2, ease: "easeOut" }}
						className="inline-flex text-base-content/50 will-change-transform"
					>
						<ChevronDown className="h-4 w-4" />
					</m.span>
				</span>
			</button>

			<div
				id={panelId}
				aria-hidden={!isOpen}
				className={`grid transition-[grid-template-rows,opacity] duration-220 ease-out ${isOpen
					? "grid-rows-[1fr] opacity-100"
					: "grid-rows-[0fr] opacity-0"
					}`}
			>
				<div className="overflow-hidden">
					<div className="space-y-3 border-t border-base-300/70 p-3.5">
						{/* Sección 1: Archivo */}
						<OptionSection
							icon={<FileEdit className="h-3.5 w-3.5" />}
							title="Archivo"
						>
							<IconTextField
								id={`${idPrefix}-custom-filename`}
								label="Nombre del archivo"
								icon={<FileEdit className="h-3.5 w-3.5" />}
								value={customFilename}
								placeholder="Usar título original"
								disabled={disabled}
								tabIndex={tabIndex}
								suffix={extensionPreview}
								onChange={onCustomFilenameChange}
							/>
						</OptionSection>

						{/* Sección 2: Metadatos */}
						<OptionSection
							icon={<Tags className="h-3.5 w-3.5" />}
							title="Metadatos"
							description="Etiquetas del archivo"
						>
							<div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
								<IconTextField
									id={`${idPrefix}-meta-title`}
									label="Título"
									icon={<Type className="h-3.5 w-3.5" />}
									value={options.metaTitle}
									placeholder="Ej. Bohemian Rhapsody"
									disabled={disabled}
									tabIndex={tabIndex}
									onChange={(v) => updateField("metaTitle", v)}
								/>
								<IconTextField
									id={`${idPrefix}-meta-artist`}
									label="Artista"
									icon={<User className="h-3.5 w-3.5" />}
									value={options.metaArtist}
									placeholder="Ej. Queen"
									disabled={disabled}
									tabIndex={tabIndex}
									onChange={(v) => updateField("metaArtist", v)}
								/>
								<IconTextField
									id={`${idPrefix}-meta-album`}
									label="Álbum"
									icon={<Disc3 className="h-3.5 w-3.5" />}
									value={options.metaAlbum}
									placeholder="Ej. A Night at the Opera"
									disabled={disabled}
									tabIndex={tabIndex}
									onChange={(v) => updateField("metaAlbum", v)}
								/>
								<IconTextField
									id={`${idPrefix}-meta-track`}
									label="Número de pista"
									icon={<Hash className="h-3.5 w-3.5" />}
									value={options.metaTrackNumber}
									placeholder="Ej. 1 o 1/12"
									disabled={disabled}
									tabIndex={tabIndex}
									maxLength={9}
									inputMode="numeric"
									error={errors.metaTrackNumber}
									onChange={(v) =>
										updateField("metaTrackNumber", sanitizeTrackNumberInput(v))
									}
								/>
								<IconTextField
									id={`${idPrefix}-meta-year`}
									label="Año"
									icon={<Calendar className="h-3.5 w-3.5" />}
									value={options.metaYear}
									placeholder="Ej. 2026"
									disabled={disabled}
									tabIndex={tabIndex}
									maxLength={4}
									inputMode="numeric"
									error={errors.metaYear}
									onChange={(v) => updateField("metaYear", sanitizeYearInput(v))}
								/>
								<IconTextField
									id={`${idPrefix}-meta-genre`}
									label="Género"
									icon={<Music2 className="h-3.5 w-3.5" />}
									value={options.metaGenre}
									placeholder="Ej. Rock, Pop"
									disabled={disabled}
									tabIndex={tabIndex}
									maxLength={40}
									onChange={(v) => updateField("metaGenre", v)}
								/>
							</div>
						</OptionSection>

						{/* Sección 3: Recorte */}
						<OptionSection
							icon={<Scissors className="h-3.5 w-3.5" />}
							title="Recorte de tiempo"
							description="MM:SS o segundos"
						>
							<div className="grid grid-cols-2 gap-2.5">
								<IconTextField
									id={`${idPrefix}-start-time`}
									label="Inicio"
									icon={<Play className="h-3.5 w-3.5" />}
									value={options.startTime}
									placeholder="0:00"
									disabled={disabled}
									tabIndex={tabIndex}
									maxLength={12}
									inputMode="decimal"
									error={errors.startTime}
									onChange={(v) =>
										updateField("startTime", sanitizeTimestampInput(v))
									}
								/>
								<IconTextField
									id={`${idPrefix}-end-time`}
									label="Fin"
									icon={<Square className="h-3.5 w-3.5" />}
									value={options.endTime}
									placeholder="1:45"
									disabled={disabled}
									tabIndex={tabIndex}
									maxLength={12}
									inputMode="decimal"
									error={errors.endTime}
									onChange={(v) =>
										updateField("endTime", sanitizeTimestampInput(v))
									}
								/>
							</div>
						</OptionSection>

						{/* Sección 4: Audio y Avanzado */}
						<OptionSection
							icon={<Gauge className="h-3.5 w-3.5" />}
							title="Audio y avanzado"
						>
							<div className="space-y-2.5">
								{showAudioQuality && (
									<div className="space-y-1.5">
										<span className="block text-[11px] font-medium text-base-content/70">
											Calidad de audio MP3 (kbps)
										</span>
										<div className="grid grid-cols-4 gap-1.5">
											{MP3_BITRATE_OPTIONS.map((bitrate: Mp3BitrateOption) => {
												const isSelected = options.audioQuality === bitrate;
												return (
													<button
														key={bitrate}
														type="button"
														tabIndex={tabIndex}
														disabled={disabled}
														onClick={() => updateField("audioQuality", bitrate)}
														className={`h-9 rounded-xl border font-mono text-xs font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${isSelected
															? "border-primary bg-primary/15 text-primary"
															: "border-base-300 bg-base-200 text-base-content/70 hover:border-primary/40 hover:text-base-content"
															}`}
													>
														{bitrate}k
													</button>
												);
											})}
										</div>
									</div>
								)}

								<IconTextField
									id={`${idPrefix}-audio-language`}
									label="Idioma de pista de audio (opcional)"
									icon={<Languages className="h-3.5 w-3.5" />}
									value={options.audioLanguage}
									placeholder="Ej. es, en, de"
									disabled={disabled}
									tabIndex={tabIndex}
									maxLength={8}
									error={errors.audioLanguage}
									onChange={(v) =>
										updateField("audioLanguage", sanitizeLanguageInput(v))
									}
								/>

								{showRapidApiFlags && (
									<div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
										<OptionToggleRow
											id={`${idPrefix}-extended-duration`}
											icon={<Timer className="h-3.5 w-3.5" />}
											label="Videos largos"
											description="Permitir duración extendida"
											checked={options.allowExtendedDuration}
											disabled={disabled}
											tabIndex={tabIndex}
											onChange={(checked) =>
												updateField("allowExtendedDuration", checked)
											}
										/>
										<OptionToggleRow
											id={`${idPrefix}-add-info`}
											icon={<Info className="h-3.5 w-3.5" />}
											label="Info adicional"
											description="Incluir metadatos extra de API"
											checked={options.addInfo}
											disabled={disabled}
											tabIndex={tabIndex}
											onChange={(checked) => updateField("addInfo", checked)}
										/>
									</div>
								)}
							</div>
						</OptionSection>

						{activeCount > 0 && !disabled && (
							<div className="flex justify-end">
								<button
									type="button"
									tabIndex={tabIndex}
									onClick={handleResetAll}
									className="inline-flex items-center gap-1.5 rounded-xl px-2.5 py-1.5 text-[11px] font-semibold text-base-content/60 transition-colors hover:bg-base-300/60 hover:text-base-content"
								>
									<RotateCcw className="h-3 w-3" />
									<span>Restablecer opciones</span>
								</button>
							</div>
						)}
					</div>
				</div>
			</div>
		</div>
	);
}
