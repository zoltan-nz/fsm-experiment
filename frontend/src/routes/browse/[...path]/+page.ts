// A dynamic rest-parameter route cannot be prerendered; it is served via the
// adapter-static SPA fallback (index.html) and resolved on the client.
export const prerender = false;

/** Normalize the rest parameter into a root-relative path once, at the boundary. */
export function load({ params }: { params: { path: string } }): { path: string } {
	return { path: params.path ?? '' };
}
