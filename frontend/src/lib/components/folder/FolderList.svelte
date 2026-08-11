<script lang="ts">
	import { Folder, Trash2 } from '@lucide/svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';

	const { connected }: { connected: boolean } = $props();

	function removeFolder(name: string): void {
		if (confirm(`Remove folder "${name}"? This deletes it from disk (empty folders only).`)) {
			fsmSocket.rmdir(name);
		}
	}
</script>

<div class="overflow-hidden rounded-base border border-surface-700/60 bg-surface-950/40">
	{#if fsmSocket.folders.length === 0}
		<p class="px-4 py-6 text-center text-sm text-surface-500 italic">No folders yet — create one above, or add one on disk and watch it appear.</p>
	{:else}
		<ul class="divide-y divide-surface-800">
			{#each fsmSocket.folders as folder (folder)}
				<li class="flex items-center justify-between gap-3 px-4 py-2.5">
					<span class="flex min-w-0 items-center gap-2.5">
						<Folder class="size-4 shrink-0 text-primary-400" />
						<span class="truncate text-sm">{folder}</span>
					</span>
					<button
						type="button"
						onclick={() => removeFolder(folder)}
						disabled={!connected}
						aria-label="Remove {folder}"
						class="btn-icon preset-tonal-error btn-icon-sm disabled:cursor-not-allowed disabled:opacity-50"
					>
						<Trash2 class="size-4" />
					</button>
				</li>
			{/each}
		</ul>
	{/if}
</div>
