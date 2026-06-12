import type { TaskState } from '$lib/types/task-state.js';

export type TaskStateKind = 'Pending' | 'Running' | 'Completed' | 'Failed' | 'Cancelled';

export function taskStateKind(state: TaskState): TaskStateKind {
	return typeof state === 'string' ? state : 'Failed';
}

export function describeTaskState(state: TaskState): string {
	return typeof state === 'string' ? state : `Failed: ${state.Failed.reason}`;
}
