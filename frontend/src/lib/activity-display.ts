import type { Component } from 'svelte';
import { Ban, CircleCheck, CircleX, Clock, FileText, Folder, Link2, LoaderCircle, RotateCcw, Wifi, WifiOff } from '@lucide/svelte';
import { WsReadyState } from '$lib/types/index.js';
import type { EntryKind, OperationView } from '$lib/types/index.js';
import type { TaskStateKind } from '$lib/task-state.js';

export type AccentRole = 'surface' | 'primary' | 'success' | 'error' | 'warning';

// Each accent maps to literal class strings — Tailwind v4 only emits classes
// it sees verbatim in source, so dynamic `bg-${role}` would be purged.
export const ACCENT: Record<AccentRole, { fill: string; ring: string; line: string; tonal: string; border: string; text: string }> = {
	surface: {
		fill: 'preset-filled-surface-500',
		ring: 'ring-surface-500/30',
		line: 'bg-surface-500',
		tonal: 'preset-tonal-surface',
		border: 'border-surface-500',
		text: 'text-surface-300'
	},
	primary: {
		fill: 'preset-filled-primary-500',
		ring: 'ring-primary-500/40',
		line: 'bg-primary-500',
		tonal: 'preset-tonal-primary',
		border: 'border-primary-500',
		text: 'text-primary-300'
	},
	success: {
		fill: 'preset-filled-success-500',
		ring: 'ring-success-500/40',
		line: 'bg-success-500',
		tonal: 'preset-tonal-success',
		border: 'border-success-500',
		text: 'text-success-300'
	},
	error: {
		fill: 'preset-filled-error-500',
		ring: 'ring-error-500/40',
		line: 'bg-error-500',
		tonal: 'preset-tonal-error',
		border: 'border-error-500',
		text: 'text-error-300'
	},
	warning: {
		fill: 'preset-filled-warning-500',
		ring: 'ring-warning-500/40',
		line: 'bg-warning-500',
		tonal: 'preset-tonal-warning',
		border: 'border-warning-500',
		text: 'text-warning-300'
	}
};

export const STATE_META: Record<TaskStateKind, { icon: Component; label: string; description: string; accent: AccentRole }> = {
	Pending: { icon: Clock, label: 'Pending', description: 'Waiting for a command.', accent: 'surface' },
	Running: { icon: LoaderCircle, label: 'Running', description: 'Executing the task…', accent: 'primary' },
	Completed: { icon: CircleCheck, label: 'Completed', description: 'Task finished successfully.', accent: 'success' },
	Failed: { icon: CircleX, label: 'Failed', description: 'Task failed.', accent: 'error' },
	Cancelled: { icon: Ban, label: 'Cancelled', description: 'Task was cancelled.', accent: 'warning' },
	Reset: { icon: RotateCcw, label: 'Reset', description: 'Machine reset to start.', accent: 'surface' }
};

export const BADGE: Record<TaskStateKind, string> = {
	Pending: 'preset-tonal-surface',
	Running: 'preset-tonal-primary',
	Completed: 'preset-tonal-success',
	Failed: 'preset-tonal-error',
	Cancelled: 'preset-tonal-warning',
	Reset: 'preset-tonal-surface'
};

// Icon, human label, and Tailwind colour per entry kind — same literal-class
// lookup pattern as ACCENT/STATE_META/BADGE/CONN, so a directory listing renders
// its rows from one source of truth. Symlinks are warning-tinted to signal they
// are inert (listed and removable, never followed).
export const ENTRY_KIND: Record<EntryKind, { icon: Component; label: string; class: string }> = {
	dir: { icon: Folder, label: 'Folder', class: 'text-primary-400' },
	file: { icon: FileText, label: 'File', class: 'text-surface-400' },
	symlink: { icon: Link2, label: 'Symlink', class: 'text-warning-400' }
};

export const CONN: Record<WsReadyState, { label: string; icon: Component; class: string; spin?: true }> = {
	[WsReadyState.open]: { label: 'Connected', icon: Wifi, class: 'preset-tonal-success' },
	[WsReadyState.connecting]: { label: 'Connecting', icon: Wifi, class: 'preset-tonal-warning' },
	[WsReadyState.closing]: { label: 'Closing', icon: WifiOff, class: 'preset-tonal-warning' },
	[WsReadyState.closed]: { label: 'Disconnected', icon: WifiOff, class: 'preset-tonal-error' },
	[WsReadyState.reconnecting]: { label: 'Reconnecting…', icon: LoaderCircle, class: 'preset-tonal-warning', spin: true }
};

/** Human label for an operation, e.g. "mkdir demo" or "list folders". */
export function operationLabel(op: OperationView): string {
	return op.command === 'list' ? 'list folders' : `${op.command} ${op.args[0] ?? ''}`.trim();
}

/** Failure reason for a failed operation, otherwise null. */
export function operationReason(op: OperationView): string | null {
	return typeof op.state !== 'string' ? op.state.Failed.reason : null;
}
