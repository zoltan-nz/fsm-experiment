<script lang="ts">
	import { Terminal } from '@lucide/svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';
</script>

<section class="space-y-2.5">
	<header class="flex items-center gap-2 text-sm font-medium text-surface-400">
		<Terminal class="size-4" />
		<span>Task output</span>
		{#if fsmSocket.logs.length > 0}
			<span class="badge preset-tonal-surface text-xs">{fsmSocket.logs.length}</span>
		{/if}
	</header>
	<div class="overflow-hidden rounded-base border border-surface-700/60 bg-surface-950/70 shadow-inner">
		<ul class="max-h-64 space-y-1 overflow-y-auto p-4 font-mono text-sm text-surface-300">
			{#if fsmSocket.logs.length === 0}
				<li class="text-surface-500 italic">Waiting for output…</li>
			{:else}
				{#each fsmSocket.logs as line, i (i)}
					<li class="flex gap-2">
						<span class="text-primary-400 select-none">›</span>
						<span class="break-all">{line}</span>
					</li>
				{/each}
			{/if}
		</ul>
	</div>
</section>
