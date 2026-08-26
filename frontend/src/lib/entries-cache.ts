import type { Entry, WsPayloadEntries } from '$lib/types/index.js';

/** Directory listings keyed by their root-relative path; "" is the watched root. */
export type EntriesByPath = Record<string, Entry[]>;

/**
 * Store one directory's listing under its own path. Returns a new object so
 * Svelte's `$state` sees the change. Writing per-path (not a global replace) is
 * what lets two in-flight listings for different directories coexist without
 * overwriting each other.
 */
export function applyEntries(cache: EntriesByPath, payload: WsPayloadEntries): EntriesByPath {
	return { ...cache, [payload.path]: payload.entries };
}
