//! Root-relative path helpers for the browse UI. "" is the watched root; all
//! paths use `/` separators, mirroring the backend `RelPath` wire contract.

/** Join a directory path and a child name into a root-relative path. */
export function joinPath(parent: string, name: string): string {
	return parent ? `${parent}/${name}` : name;
}

export type Crumb = { label: string; path: string };

/**
 * Cumulative breadcrumbs from the root down to `path`. The root ("") is always
 * the first crumb, so "a/b" yields root -> a -> a/b.
 */
export function breadcrumbs(path: string): Crumb[] {
	const crumbs: Crumb[] = [{ label: 'root', path: '' }];
	if (!path) return crumbs;

	let acc = '';
	for (const segment of path.split('/')) {
		acc = acc ? `${acc}/${segment}` : segment;
		crumbs.push({ label: segment, path: acc });
	}
	return crumbs;
}
