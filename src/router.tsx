import { createHashRouter, RouterProvider } from "react-router-dom";
import Home from "./pages/home";

export const router = createHashRouter([
	{
		path: "/",
		element: <Home />,
	},
]);

export function AppRouter() {
	return <RouterProvider router={router} />;
}

export default AppRouter;
