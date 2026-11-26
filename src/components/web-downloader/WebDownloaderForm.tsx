import { Globe } from "lucide-react";
import { m } from "motion/react";

export function WebDownloaderForm() {
	return (
		<m.section
			initial={{ opacity: 0, y: 8 }}
			animate={{ opacity: 1, y: 0 }}
			transition={{ duration: 0.2, ease: "easeOut" }}
			className="surface-card flex flex-col items-center justify-center gap-3 rounded-3xl p-8 text-center will-change-transform"
		>
			<div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-primary/12 text-primary">
				<Globe className="h-6 w-6" />
			</div>
			<h2 className="text-lg font-bold text-base-content">Hello world</h2>
			<p className="text-sm text-base-content/60">
				Descargador para páginas en general próximamente.
			</p>
		</m.section>
	);
}
