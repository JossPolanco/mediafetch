import { useCallback, useEffect, useRef, useState } from "react";

export type DownloadRunOutcome =
	| { status: "completed" }
	| { status: "cancelled" }
	| { status: "error"; error: string };

export type QueueItemStatus =
	| "pending"
	| "downloading"
	| "completed"
	| "error"
	| "cancelled";

export interface QueueItem<TPayload> {
	id: string;
	title: string;
	subtitle?: string;
	thumbnailUrl?: string | null;
	formatLabel: string;
	status: QueueItemStatus;
	error?: string | null;
	payload: TPayload;
}

export interface NewQueueItemInput<TPayload> {
	title: string;
	subtitle?: string;
	thumbnailUrl?: string | null;
	formatLabel: string;
	payload: TPayload;
}

let queueIdCounter = 0;
function nextQueueId(): string {
	queueIdCounter += 1;
	return `q_${Date.now()}_${queueIdCounter}`;
}

export function useDownloadQueue<TPayload>(
	executor: (payload: TPayload) => Promise<DownloadRunOutcome>,
	isBusy: boolean,
) {
	const [items, setItems] = useState<QueueItem<TPayload>[]>([]);
	const [isRunning, setIsRunning] = useState<boolean>(false);

	const itemsRef = useRef<QueueItem<TPayload>[]>(items);
	const isRunningRef = useRef<boolean>(isRunning);
	const isProcessingItemRef = useRef<boolean>(false);
	const executorRef = useRef(executor);

	itemsRef.current = items;
	isRunningRef.current = isRunning;
	executorRef.current = executor;

	const processNext = useCallback(async () => {
		if (!isRunningRef.current || isProcessingItemRef.current) {
			return;
		}

		const nextItem = itemsRef.current.find((item) => item.status === "pending");
		if (!nextItem) {
			setIsRunning(false);
			return;
		}

		isProcessingItemRef.current = true;
		setItems((prev) =>
			prev.map((item) =>
				item.id === nextItem.id
					? { ...item, status: "downloading", error: null }
					: item,
			),
		);

		try {
			const outcome = await executorRef.current(nextItem.payload);
			if (outcome.status === "completed") {
				setItems((prev) =>
					prev.map((item) =>
						item.id === nextItem.id
							? { ...item, status: "completed", error: null }
							: item,
					),
				);
			} else if (outcome.status === "cancelled") {
				setItems((prev) =>
					prev.map((item) =>
						item.id === nextItem.id
							? { ...item, status: "cancelled", error: null }
							: item,
					),
				);
				setIsRunning(false);
			} else {
				setItems((prev) =>
					prev.map((item) =>
						item.id === nextItem.id
							? { ...item, status: "error", error: outcome.error }
							: item,
					),
				);
			}
		} catch (err: unknown) {
			const msg =
				typeof err === "string"
					? err
					: err instanceof Error
						? err.message
						: "Error inesperado al procesar este elemento de la cola.";
			setItems((prev) =>
				prev.map((item) =>
					item.id === nextItem.id
						? { ...item, status: "error", error: msg }
						: item,
				),
			);
		} finally {
			isProcessingItemRef.current = false;
		}
	}, []);

	useEffect(() => {
		if (!isRunning || isBusy || isProcessingItemRef.current) {
			return;
		}
		const hasPending = items.some((item) => item.status === "pending");
		if (hasPending) {
			void processNext();
		} else {
			setIsRunning(false);
		}
	}, [items, isRunning, isBusy, processNext]);

	const enqueue = useCallback((input: NewQueueItemInput<TPayload>) => {
		const newItem: QueueItem<TPayload> = {
			id: nextQueueId(),
			title: input.title,
			subtitle: input.subtitle,
			thumbnailUrl: input.thumbnailUrl ?? null,
			formatLabel: input.formatLabel,
			status: "pending",
			error: null,
			payload: input.payload,
		};
		setItems((prev) => [...prev, newItem]);
	}, []);

	const startQueue = useCallback(() => {
		if (itemsRef.current.some((item) => item.status === "pending")) {
			setIsRunning(true);
		}
	}, []);

	const removeItem = useCallback((id: string) => {
		setItems((prev) =>
			prev.filter((item) => item.id !== id || item.status === "downloading"),
		);
	}, []);

	const retryItem = useCallback((id: string) => {
		setItems((prev) =>
			prev.map((item) =>
				item.id === id && item.status !== "downloading"
					? { ...item, status: "pending", error: null }
					: item,
			),
		);
		setIsRunning(true);
	}, []);

	const clearCompleted = useCallback(() => {
		setItems((prev) => prev.filter((item) => item.status !== "completed"));
	}, []);

	const clearAll = useCallback(() => {
		setIsRunning(false);
		setItems((prev) => prev.filter((item) => item.status === "downloading"));
	}, []);

	const pendingCount = items.filter((item) => item.status === "pending").length;
	const completedCount = items.filter(
		(item) => item.status === "completed",
	).length;

	return {
		items,
		isRunning,
		pendingCount,
		completedCount,
		enqueue,
		startQueue,
		removeItem,
		retryItem,
		clearCompleted,
		clearAll,
	};
}
