import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type AppTheme = "aurora" | "dark";

const THEME_STORAGE_KEY = "yt-downloader-theme";

function getInitialTheme(): AppTheme {
	if (typeof document !== "undefined") {
		const attr = document.documentElement.getAttribute("data-theme");
		if (attr === "aurora" || attr === "dark") {
			return attr;
		}
	}
	try {
		const saved = localStorage.getItem(THEME_STORAGE_KEY);
		if (saved === "aurora" || saved === "dark") {
			return saved;
		}
	} catch {
		// Ignore storage access errors in restricted WebViews
	}
	return "aurora";
}

export function useTheme() {
	const [theme, setThemeState] = useState<AppTheme>(getInitialTheme);

	useEffect(() => {
		document.documentElement.setAttribute("data-theme", theme);
		const metaTheme = document.querySelector('meta[name="theme-color"]');
		if (metaTheme) {
			metaTheme.setAttribute(
				"content",
				theme === "dark" ? "#0b0f19" : "#eef3fb",
			);
		}
		try {
			localStorage.setItem(THEME_STORAGE_KEY, theme);
		} catch {
			// Ignore storage write errors
		}
		void invoke("save_app_settings", { payload: { theme } }).catch(() => {
			// Ignore when running outside Tauri runtime (plain Vite browser preview)
		});
	}, [theme]);

	const toggleTheme = useCallback(() => {
		setThemeState((prev) => (prev === "aurora" ? "dark" : "aurora"));
	}, []);

	const setTheme = useCallback((nextTheme: AppTheme) => {
		setThemeState(nextTheme);
	}, []);

	return {
		theme,
		isDark: theme === "dark",
		toggleTheme,
		setTheme,
	};
}
