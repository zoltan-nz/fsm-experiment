import { describe, expect, it } from 'vitest';
import { breadcrumbs, joinPath } from './entry-path.js';

describe('joinPath', () => {
	it('returns the bare name at the root', () => {
		expect(joinPath('', 'a')).toBe('a');
	});

	it('joins a nested path with a slash', () => {
		expect(joinPath('a/b', 'c')).toBe('a/b/c');
	});
});

describe('breadcrumbs', () => {
	it('is just the root at the top level', () => {
		expect(breadcrumbs('')).toEqual([{ label: 'root', path: '' }]);
	});

	it('accumulates a path segment by segment', () => {
		expect(breadcrumbs('a/b')).toEqual([
			{ label: 'root', path: '' },
			{ label: 'a', path: 'a' },
			{ label: 'b', path: 'a/b' }
		]);
	});
});
