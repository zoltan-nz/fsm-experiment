<script lang="ts">
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { taskStateKind, taskStateStage, type TaskStateKind } from '$lib/task-state.js';
	import { ACCENT, STATE_META } from '$lib/activity-display.js';
	import type { OperationView } from '$lib/types/index.js';

	const latestOp = $derived<OperationView | null>(fsmSocket.operations[0] ?? null);
	const kind = $derived<TaskStateKind>(latestOp ? taskStateKind(latestOp.state) : 'Pending');

	// The three pipeline nodes. The terminal node mirrors whichever end-state was
	// actually reached (Completed / Failed / Cancelled), defaulting to Completed.
	const pipeline = $derived.by(() => {
		const stage = taskStateStage(kind);
		const terminalKind: TaskStateKind = kind === 'Failed' || kind === 'Cancelled' ? kind : 'Completed';
		const nodes = [
			{ key: 'Pending' as const, ...STATE_META.Pending },
			{ key: 'Running' as const, ...STATE_META.Running },
			{ key: 'Terminal' as const, ...STATE_META[terminalKind] }
		];
		return nodes.map((node, i) => ({
			...node,
			status: (i < stage ? 'done' : i === stage ? 'active' : 'todo') as 'done' | 'active' | 'todo'
		}));
	});
</script>

<div class="flex items-start">
	{#each pipeline as node, i (node.key)}
		{@const Icon = node.icon}
		{@const accent = ACCENT[node.accent]}
		<div class="flex w-24 shrink-0 flex-col items-center gap-2.5 text-center">
			<span
				class="grid size-12 place-items-center rounded-full transition-all duration-300
					{node.status === 'todo' ? 'border border-surface-700 bg-surface-800/60 text-surface-500' : `${accent.fill} ${node.status === 'active' ? `ring-4 ${accent.ring}` : 'opacity-90'}`}"
			>
				<Icon class="size-5 {node.key === 'Running' && node.status === 'active' ? 'animate-spin' : ''}" />
			</span>
			<span class="text-xs font-medium {node.status === 'active' ? `${accent.text} font-semibold` : node.status === 'done' ? 'text-surface-200' : 'text-surface-500'}">
				{node.label}
			</span>
		</div>
		{#if i < pipeline.length - 1}
			{@const filled = pipeline[i + 1].status !== 'todo'}
			<div
				class="mt-6 h-0.5 flex-1 rounded-full transition-colors duration-300
					{filled ? ACCENT[pipeline[i + 1].accent].line : 'bg-surface-700'}"
			></div>
		{/if}
	{/each}
</div>
