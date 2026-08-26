import { describe, expect, it } from 'vitest';
import { applyEntries, type EntriesByPath } from './entries-cache.js';
import type { Entry } from '$lib/types/index.js';

const dir = (name: string): Entry => ({ name, kind: 'dir' });

describe('applyEntries', () => {
	it('stores a listing under its own path', () => {
		const next = applyEntries({}, { path: 'a', entries: [dir('b')] });
		expect(next).toEqual({ a: [dir('b')] });
	});

	it('keeps the root listing under the empty-string key', () => {
		const next = applyEntries({}, { path: '', entries: [dir('a')] });
		expect(next['']).toEqual([dir('a')]);
	});

	it('does not overwrite a different directory', () => {
		const cache: EntriesByPath = { a: [dir('b')] };
		const next = applyEntries(cache, { path: 'x', entries: [dir('y')] });
		// Both listings coexist; the earlier one is untouched.
		expect(next).toEqual({ a: [dir('b')], x: [dir('y')] });
	});

	it('replaces the listing for the same directory with the latest', () => {
		const cache: EntriesByPath = { a: [dir('old')] };
		const next = applyEntries(cache, { path: 'a', entries: [dir('new')] });
		expect(next.a).toEqual([dir('new')]);
	});

	it('returns a new object rather than mutating the input', () => {
		const cache: EntriesByPath = {};
		const next = applyEntries(cache, { path: 'a', entries: [] });
		expect(next).not.toBe(cache);
		expect(cache).toEqual({});
	});
});
