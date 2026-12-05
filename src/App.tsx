import { domAnimation, LazyMotion, MotionConfig } from "motion/react";
import { UpdateBanner } from "./components/UpdateBanner";
import AppRouter from "./router";

export default function App() {
	return (
		<LazyMotion features={domAnimation} strict>
			<MotionConfig reducedMotion="user">
				<AppRouter />
				<UpdateBanner />
			</MotionConfig>
		</LazyMotion>
	);
}
