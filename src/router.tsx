import { createHashRouter, Navigate, RouterProvider } from "react-router-dom";
import YoutubeDownloader from "./pages/youtube-downloader";
import WebDownloader from "./pages/web-downloader";
import { AppLayout } from "./components/layout";

export const router = createHashRouter([
	{
		path: "/",
		element: <AppLayout />,
		children: [
			{
				index: true,
				element: <YoutubeDownloader />,
			},
			{
				path: "web",
				element: <WebDownloader />,
			},
			{
				path: "*",
				element: <Navigate to="/" replace />,
			},
		],
	},
]);

export function AppRouter() {
	return <RouterProvider router={router} />;
}

export default AppRouter;
