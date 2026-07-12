import { describe, expect, it } from 'vitest';
import { operationLabel, operationReason } from './activity-display.js';
import type { OperationView } from '$lib/types/index.js';

function op(overrides: Partial<OperationView> = {}): OperationView {
	return { id: '1', command: 'mkdir', args: ['demo'], state: 'Pending', ...overrides };
}

describe('operationLabel', () => {
	it('formats a command with its first argument', () => {
		expect(operationLabel(op({ command: 'mkdir', args: ['demo'] }))).toBe('mkdir demo');
	});

	it('labels list operations without an argument', () => {
		expect(operationLabel(op({ command: 'list', args: [] }))).toBe('list folders');
	});

	it('formats a rmdir command with its first argument', () => {
		expect(operationLabel(op({ command: 'rmdir', args: ['demo'] }))).toBe('rmdir demo');
	});
});

describe('operationReason', () => {
	it('returns null for non-failed states', () => {
		expect(operationReason(op({ state: 'Completed' }))).toBeNull();
	});

	it('returns the failure reason for a Failed state', () => {
		expect(operationReason(op({ state: { Failed: { reason: 'boom' } } }))).toBe('boom');
	});
});
