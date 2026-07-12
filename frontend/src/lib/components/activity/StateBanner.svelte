<script lang="ts">
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { taskStateKind, type TaskStateKind } from '$lib/task-state.js';
	import { ACCENT, STATE_META, operationLabel, operationReason } from '$lib/activity-display.js';
	import type { OperationView } from '$lib/types/index.js';

	const latestOp = $derived<OperationView | null>(fsmSocket.operations[0] ?? null);
	const kind = $derived<TaskStateKind>(latestOp ? taskStateKind(latestOp.state) : 'Pending');

	const HeroIcon = $derived(STATE_META[kind].icon);
	const heroAccent = $derived(STATE_META[kind].accent);
	const heroDescription = $derived.by(() => {
		if (!latestOp) return 'Waiting for a command.';
		const reason = operationReason(latestOp);
		return reason ? `${operationLabel(latestOp)} — ${reason}` : operationLabel(latestOp);
	});
</script>

<div class="flex items-center gap-4 rounded-base border-l-4 {ACCENT[heroAccent].border} {ACCENT[heroAccent].tonal} px-5 py-4">
	<span class="grid size-11 shrink-0 place-items-center rounded-full {ACCENT[heroAccent].fill}">
		<HeroIcon class="size-5 {kind === 'Running' ? 'animate-spin' : ''}" />
	</span>
	<div class="min-w-0">
		<p class="text-sm font-semibold tracking-tight">{STATE_META[kind].label}</p>
		<p class="truncate text-sm text-surface-300">{heroDescription}</p>
	</div>
</div>
