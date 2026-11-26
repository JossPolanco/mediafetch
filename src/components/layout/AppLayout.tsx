import { Outlet } from "react-router-dom";
import { AppHeader } from "./AppHeader";
import Dockbar from "../Dockbar";

export function AppLayout() {
	return (
		<Dockbar>
			<main className="app-canvas flex min-h-dvh flex-col px-4 py-4 text-base-content sm:px-6 sm:py-6">
				<AppHeader />

				<div className="mx-auto mt-5 w-full max-w-xl pb-24 sm:mt-7">
					<Outlet />
				</div>
			</main>
		</Dockbar>
	);
}
