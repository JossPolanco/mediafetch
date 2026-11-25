import { domAnimation, LazyMotion, MotionConfig } from "motion/react";
import AppRouter from "./router";

export default function App() {
	return (
		<LazyMotion features={domAnimation} strict>
			<MotionConfig reducedMotion="user">
				<AppRouter />
			</MotionConfig>
		</LazyMotion>
	);
}
