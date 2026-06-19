import type { TaskState } from '$lib/types/task-state.js';

export type TaskStateKind = 'Pending' | 'Running' | 'Completed' | 'Failed' | 'Cancelled' | 'Reset';

export function taskStateKind(state: TaskState): TaskStateKind {
	return typeof state === 'string' ? state : 'Failed';
}

export function describeTaskState(state: TaskState): string {
	return typeof state === 'string' ? state : `Failed: ${state.Failed.reason}`;
}

/**
 * Which lifecycle stage a state occupies in the happy-path pipeline:
 * 0 = not started (Pending / Reset), 1 = Running, 2 = terminal
 * (Completed / Failed / Cancelled). Drives the visual state pipeline.
 */
export function taskStateStage(kind: TaskStateKind): 0 | 1 | 2 {
	switch (kind) {
		case 'Running':
			return 1;
		case 'Completed':
		case 'Failed':
		case 'Cancelled':
			return 2;
		default:
			return 0; // Pending, Reset
	}
}
