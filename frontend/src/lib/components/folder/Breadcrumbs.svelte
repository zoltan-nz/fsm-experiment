<script lang="ts">
	import { ChevronRight } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { breadcrumbs } from '$lib/entry-path.js';

	const { path }: { path: string } = $props();

	const crumbs = $derived(breadcrumbs(path));
</script>

<nav aria-label="Breadcrumb" class="flex flex-wrap items-center gap-1 text-sm">
	{#each crumbs as crumb, index (crumb.path)}
		{#if index > 0}
			<ChevronRight class="size-3.5 text-surface-600" aria-hidden="true" />
		{/if}

		{#if index === crumbs.length - 1}
			<!-- Current directory: not a link. -->
			<span aria-current="page" class="font-medium text-surface-200">{crumb.label}</span>
		{:else}
			<!-- The root crumb goes home; deeper crumbs resolve the browse route. -->
			<a href={crumb.path ? resolve('/browse/[...path]', { path: crumb.path }) : resolve('/')} class="text-surface-400 hover:text-primary-300 hover:underline">
				{crumb.label}
			</a>
		{/if}
	{/each}
</nav>
