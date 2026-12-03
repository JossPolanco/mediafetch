import { useLocation, useNavigate } from "react-router-dom";
import { Globe, Play, Settings } from "lucide-react";
import type { ReactNode } from "react";
import { m } from "motion/react";

export type DockSection = "youtube" | "web" | "settings";

interface DockItem {
    id: DockSection;
    label: string;
    path: string;
    icon: typeof Play;
}

const DOCK_ITEMS: readonly DockItem[] = [
    {
        id: "youtube",
        label: "YouTube",
        path: "/",
        icon: Play,
    },
    {
        id: "web",
        label: "Web",
        path: "/web",
        icon: Globe,
    },
    {
        id: "settings",
        label: "Ajustes",
        path: "/settings",
        icon: Settings,
    },
];

export interface DockbarProps {
    children?: ReactNode;
}

export function Dockbar({ children }: DockbarProps) {
    const navigate = useNavigate();
    const { pathname } = useLocation();

    const activeSection: DockSection = pathname.startsWith("/settings")
        ? "settings"
        : pathname.startsWith("/web")
            ? "web"
            : "youtube";

    const handleNavigate = (path: string) => {
        if (pathname !== path) {
            navigate(path);
        }
    };

    return (
        <>
            {children}

            <nav
                aria-label="Navegación de descargadores"
                className="dock z-40 border-t border-base-300/80 bg-base-200/95 text-base-content shadow-lg backdrop-blur"
            >
                {DOCK_ITEMS.map(({ id, label, path, icon: Icon }) => {
                    const isActive = activeSection === id;

                    return (
                        <m.button
                            key={id}
                            whileTap={{ scale: 0.92 }}
                            transition={{ duration: 0.12 }}
                            type="button"
                            aria-current={isActive ? "page" : undefined}
                            className={
                                isActive
                                    ? "dock-active text-primary"
                                    : "text-base-content/70 hover:text-base-content"
                            }
                            onClick={() => handleNavigate(path)}
                        >
                            <Icon size={18} />
                            <span className="dock-label">{label}</span>
                        </m.button>
                    );
                })}
            </nav>
        </>
    );
}

export default Dockbar;