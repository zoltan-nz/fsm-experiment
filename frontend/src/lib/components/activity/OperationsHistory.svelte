<script lang="ts">
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { taskStateKind } from '$lib/task-state.js';
	import { BADGE, operationLabel, operationReason } from '$lib/activity-display.js';
</script>

<section class="space-y-2.5">
	<header class="flex items-center gap-2 text-sm font-medium text-surface-400">
		<span>Recent operations</span>
		{#if fsmSocket.operations.length > 0}
			<span class="badge preset-tonal-surface text-xs">{fsmSocket.operations.length}</span>
		{/if}
	</header>
	{#if fsmSocket.operations.length === 0}
		<p class="text-sm text-surface-500 italic">No operations yet.</p>
	{:else}
		<ul class="space-y-1.5">
			{#each fsmSocket.operations as op (op.id)}
				{@const opKind = taskStateKind(op.state)}
				{@const reason = operationReason(op)}
				<li class="flex items-center justify-between gap-3 rounded-base border border-surface-800 bg-surface-950/40 px-3.5 py-2">
					<span class="flex min-w-0 flex-col">
						<span class="truncate font-mono text-sm">{operationLabel(op)}</span>
						{#if reason}
							<span class="truncate text-xs text-error-300">{reason}</span>
						{/if}
					</span>
					<span class="badge {BADGE[opKind]} shrink-0 text-xs">{opKind}</span>
				</li>
			{/each}
		</ul>
	{/if}
</section>
