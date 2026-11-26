import { Moon, Sun } from "lucide-react";
import { useTheme } from "./useTheme";
import { m } from "motion/react";

export function ThemeToggle() {
	const { theme, isDark, toggleTheme } = useTheme();

	return (
		<m.button
			type="button"
			role="switch"
			aria-checked={isDark}
			aria-label={`Cambiar tema (actual: ${theme === "aurora" ? "Aurora" : "Dark"})`}
			whileTap={{ scale: 0.97 }}
			onClick={toggleTheme}
			className="group relative inline-grid h-9 shrink-0 grid-cols-2 items-center rounded-full border border-base-300/90 bg-base-200 p-1 text-[11px] font-semibold shadow-2xs transition-colors hover:border-primary/40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:h-10 sm:text-xs"
		>
			{/* GPU-composited sliding thumb (translateX only, zero layout reflow) */}
			<m.span
				aria-hidden="true"
				initial={false}
				animate={{ x: isDark ? "100%" : "0%" }}
				transition={{
					type: "spring",
					stiffness: 440,
					damping: 34,
					mass: 0.8,
				}}
				className="pointer-events-none absolute inset-y-1 left-1 w-[calc(50%-0.25rem)] rounded-full bg-primary shadow-xs will-change-transform"
			/>

			<span
				className={`relative z-10 flex items-center justify-center gap-1 px-2.5 py-1 transition-colors duration-150 sm:gap-1.5 sm:px-3 sm:py-1.5 ${!isDark
					? "text-primary-content"
					: "text-base-content/65 group-hover:text-base-content"
					}`}
			>
				<Sun className="h-3.5 w-3.5 shrink-0" />
				<span>Aurora</span>
			</span>

			<span
				className={`relative z-10 flex items-center justify-center gap-1 px-2.5 py-1 transition-colors duration-150 sm:gap-1.5 sm:px-3 sm:py-1.5 ${isDark
					? "text-primary-content"
					: "text-base-content/65 group-hover:text-base-content"
					}`}
			>
				<Moon className="h-3.5 w-3.5 shrink-0" />
				<span>Dark</span>
			</span>
		</m.button>
	);
}
