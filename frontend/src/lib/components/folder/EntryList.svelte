<script lang="ts">
	import { Trash2 } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { ENTRY_KIND } from '$lib/activity-display.js';
	import { joinPath } from '$lib/entry-path.js';
	import type { Entry } from '$lib/types/index.js';

	type EntryListProps = { path: string; connected: boolean };
	const { path, connected }: EntryListProps = $props();

	const entries = $derived<Entry[]>(fsmSocket.entries[path] ?? []);

	// Name of the row awaiting an inline delete confirmation (never window.confirm).
	let pendingDelete = $state<string | null>(null);

	function confirmDelete(entry: Entry): void {
		const target = joinPath(path, entry.name);
		// A directory is removed with rmdir; files and symlinks with rm.
		if (entry.kind === 'dir') {
			fsmSocket.rmdir(target);
		} else {
			fsmSocket.rm(target);
		}
		pendingDelete = null;
	}
</script>

<div class="overflow-hidden rounded-base border border-surface-700/60 bg-surface-950/40">
	{#if entries.length === 0}
		<p class="px-4 py-6 text-center text-sm text-surface-500 italic">Empty — create something above, or add it on disk and watch it appear.</p>
	{:else}
		<ul class="divide-y divide-surface-800">
			{#each entries as entry (entry.name)}
				<!-- Capitalized const so Svelte reads it as a component. -->
				{@const KindIcon = ENTRY_KIND[entry.kind].icon}
				{@const kindClass = ENTRY_KIND[entry.kind].class}
				<li class="flex items-center justify-between gap-3 px-4 py-2.5">
					{#if entry.kind === 'dir'}
						<!-- Only directories are drillable. -->
						<a href={resolve('/browse/[...path]', { path: joinPath(path, entry.name) })} class="flex min-w-0 items-center gap-2.5 hover:text-primary-400">
							<KindIcon class="size-4 shrink-0 {kindClass}" />
							<span class="truncate text-sm">{entry.name}</span>
						</a>
					{:else}
						<!-- Files and symlinks are inert; the badge names the kind. -->
						<span class="flex min-w-0 items-center gap-2.5">
							<KindIcon class="size-4 shrink-0 {kindClass}" />
							<span class="truncate text-sm">{entry.name}</span>
							<span class="badge shrink-0 preset-tonal-surface text-xs">
								{ENTRY_KIND[entry.kind].label}
							</span>
						</span>
					{/if}

					{#if pendingDelete === entry.name}
						<!-- Inline confirm, no browser-native dialog. -->
						<span class="flex shrink-0 items-center gap-1.5">
							<button
								type="button"
								onclick={() => confirmDelete(entry)}
								disabled={!connected}
								class="btn preset-filled-error-500 btn-sm disabled:cursor-not-allowed disabled:opacity-50"
							>
								Delete
							</button>
							<button type="button" onclick={() => (pendingDelete = null)} class="btn preset-tonal-surface btn-sm"> Cancel </button>
						</span>
					{:else}
						<button
							type="button"
							onclick={() => (pendingDelete = entry.name)}
							disabled={!connected}
							aria-label="Remove {entry.name}"
							class="btn-icon preset-tonal-error btn-icon-sm disabled:cursor-not-allowed disabled:opacity-50"
						>
							<Trash2 class="size-4" />
						</button>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</div>
