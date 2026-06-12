<script lang="ts">
	import { FsmSocket } from '$lib/socket.svelte.js';
	import { WsReadyState } from '$lib/types/ws-ready-state.js';
	import { describeTaskState, taskStateKind, type TaskStateKind } from '$lib/task-state.js';

	// Direct h2 WS to the backend origin (Extended CONNECT, RFC 8441).
	const socket = new FsmSocket('wss://localhost:3000/api/ws');

	$effect(() => {
		return () => socket.close();
	});

	let folderName = $state('');

	const kind = $derived(taskStateKind(socket.taskState));
	const disabled = $derived(socket.status !== WsReadyState.open || kind === 'Running');

	const badgeClasses: Record<TaskStateKind, string> = {
		Pending: 'bg-slate-500/20 text-slate-300 ring-slate-400/30',
		Running: 'bg-sky-500/20 text-sky-300 ring-sky-400/30 animate-pulse',
		Completed: 'bg-emerald-500/20 text-emerald-300 ring-emerald-400/30',
		Failed: 'bg-rose-500/20 text-rose-300 ring-rose-400/30',
		Cancelled: 'bg-amber-500/20 text-amber-300 ring-amber-400/30'
	};

	function createFolder(event: SubmitEvent): void {
		event.preventDefault();
		socket.send({ type: 'Run', payload: { command: 'mkdir', args: [folderName] } });
		folderName = '';
	}
</script>

<div class="min-h-screen bg-slate-950 px-4 py-10 text-slate-100">
	<div class="mx-auto max-w-2xl space-y-6 rounded-2xl border border-white/10 bg-white/5 p-6 shadow-xl backdrop-blur-xl">
		<header class="flex items-center justify-between">
			<h1 class="text-lg font-semibold tracking-tight">mkdir task console</h1>
			<p class="flex items-center gap-2 text-sm text-slate-400">
				<span class="size-2 rounded-full {socket.status === WsReadyState.open ? 'bg-emerald-400' : socket.status === WsReadyState.connecting ? 'bg-amber-400' : 'bg-rose-400'}"
				></span>
				{socket.status}
			</p>
		</header>

		<p class="flex items-center gap-3">
			<span class="text-sm text-slate-400">Task state</span>
			<span class="inline-flex items-center rounded-full px-3 py-1 text-sm font-medium ring-1 {badgeClasses[kind]}">
				{describeTaskState(socket.taskState)}
			</span>
		</p>

		<form onsubmit={createFolder} class="flex items-end gap-3">
			<label class="flex-1 space-y-1">
				<span class="text-sm text-slate-400">Folder name (created in the sandbox)</span>
				<input
					type="text"
					bind:value={folderName}
					required
					maxlength="64"
					pattern="[A-Za-z0-9._\-]+"
					title="Letters, digits, dot, dash and underscore only"
					class="w-full rounded-lg border border-white/10 bg-slate-900/60 px-3 py-2 outline-none placeholder:text-slate-500 focus:border-sky-400/50 focus:ring-2 focus:ring-sky-400/20"
					placeholder="demo"
				/>
			</label>
			<button type="submit" {disabled} class="rounded-lg bg-sky-600 px-4 py-2 font-medium transition hover:bg-sky-500 disabled:cursor-not-allowed disabled:opacity-40">
				Create folder
			</button>
		</form>

		<section class="space-y-2">
			<h2 class="text-sm font-medium text-slate-400">Task log</h2>
			<ul class="max-h-64 space-y-1 overflow-y-auto font-mono text-sm text-slate-300">
				{#each socket.logs as line, i (i)}
					<li>{line}</li>
				{/each}
			</ul>
		</section>

		<details class="text-sm text-slate-500">
			<summary class="cursor-pointer select-none">Raw messages ({socket.messages.length})</summary>
			<ul class="mt-2 max-h-48 space-y-1 overflow-y-auto font-mono text-xs">
				{#each socket.messages as received (received.seq)}
					<li>{JSON.stringify(received.envelope)}</li>
				{/each}
			</ul>
		</details>
	</div>
</div>
