<script lang="ts">
	import type { Component } from 'svelte';
	import { AppBar, Progress } from '@skeletonlabs/skeleton-svelte';
	import {
		Ban,
		CircleCheck,
		CircleX,
		Clock,
		Folder,
		FolderPlus,
		LoaderCircle,
		RefreshCw,
		RotateCcw,
		Terminal,
		Trash2,
		Wifi,
		WifiOff
	} from '@lucide/svelte';
	import { FsmSocket } from '$lib/socket.svelte.js';
	import { WsReadyState } from '$lib/types/ws-ready-state.js';
	import { taskStateKind, taskStateStage, type TaskStateKind } from '$lib/task-state.js';
	import type { OperationView } from '$lib/types/operation-view.js';

	const socket = new FsmSocket('wss://localhost:3000/api/ws');

	$effect(() => {
		return () => socket.close();
	});

	let folderName = $state('');

	const connected = $derived(socket.status === WsReadyState.open);
	// The pipeline + banner reflect the most recent operation; idle = Pending.
	const latestOp = $derived<OperationView | null>(socket.operations[0] ?? null);
	const kind = $derived<TaskStateKind>(latestOp ? taskStateKind(latestOp.state) : 'Pending');

	type AccentRole = 'surface' | 'primary' | 'success' | 'error' | 'warning';

	// Each accent maps to literal class strings — Tailwind v4 only emits classes
	// it sees verbatim in source, so dynamic `bg-${role}` would be purged.
	const ACCENT: Record<
		AccentRole,
		{ fill: string; ring: string; line: string; tonal: string; border: string; text: string }
	> = {
		surface: {
			fill: 'preset-filled-surface-500',
			ring: 'ring-surface-500/30',
			line: 'bg-surface-500',
			tonal: 'preset-tonal-surface',
			border: 'border-surface-500',
			text: 'text-surface-300'
		},
		primary: {
			fill: 'preset-filled-primary-500',
			ring: 'ring-primary-500/40',
			line: 'bg-primary-500',
			tonal: 'preset-tonal-primary',
			border: 'border-primary-500',
			text: 'text-primary-300'
		},
		success: {
			fill: 'preset-filled-success-500',
			ring: 'ring-success-500/40',
			line: 'bg-success-500',
			tonal: 'preset-tonal-success',
			border: 'border-success-500',
			text: 'text-success-300'
		},
		error: {
			fill: 'preset-filled-error-500',
			ring: 'ring-error-500/40',
			line: 'bg-error-500',
			tonal: 'preset-tonal-error',
			border: 'border-error-500',
			text: 'text-error-300'
		},
		warning: {
			fill: 'preset-filled-warning-500',
			ring: 'ring-warning-500/40',
			line: 'bg-warning-500',
			tonal: 'preset-tonal-warning',
			border: 'border-warning-500',
			text: 'text-warning-300'
		}
	};

	const STATE_META: Record<
		TaskStateKind,
		{ icon: Component; label: string; description: string; accent: AccentRole }
	> = {
		Pending: { icon: Clock, label: 'Pending', description: 'Waiting for a command.', accent: 'surface' },
		Running: { icon: LoaderCircle, label: 'Running', description: 'Executing the task…', accent: 'primary' },
		Completed: { icon: CircleCheck, label: 'Completed', description: 'Task finished successfully.', accent: 'success' },
		Failed: { icon: CircleX, label: 'Failed', description: 'Task failed.', accent: 'error' },
		Cancelled: { icon: Ban, label: 'Cancelled', description: 'Task was cancelled.', accent: 'warning' },
		Reset: { icon: RotateCcw, label: 'Reset', description: 'Machine reset to start.', accent: 'surface' }
	};

	// The three pipeline nodes. The terminal node mirrors whichever end-state was
	// actually reached (Completed / Failed / Cancelled), defaulting to Completed.
	const pipeline = $derived.by(() => {
		const stage = taskStateStage(kind);
		const terminalKind: TaskStateKind =
			kind === 'Failed' || kind === 'Cancelled' ? kind : 'Completed';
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

	const HeroIcon = $derived(STATE_META[kind].icon);
	const heroAccent = $derived(STATE_META[kind].accent);
	const heroDescription = $derived.by(() => {
		if (!latestOp) return 'Waiting for a command.';
		const reason = operationReason(latestOp);
		return reason ? `${operationLabel(latestOp)} — ${reason}` : operationLabel(latestOp);
	});

	const CONN: Record<WsReadyState, { label: string; icon: Component; class: string }> = {
		[WsReadyState.open]: { label: 'Connected', icon: Wifi, class: 'preset-tonal-success' },
		[WsReadyState.connecting]: { label: 'Connecting', icon: Wifi, class: 'preset-tonal-warning' },
		[WsReadyState.closing]: { label: 'Closing', icon: WifiOff, class: 'preset-tonal-warning' },
		[WsReadyState.closed]: { label: 'Disconnected', icon: WifiOff, class: 'preset-tonal-error' }
	};
	const ConnIcon = $derived(CONN[socket.status].icon);

	const BADGE: Record<TaskStateKind, string> = {
		Pending: 'preset-tonal-surface',
		Running: 'preset-tonal-primary',
		Completed: 'preset-tonal-success',
		Failed: 'preset-tonal-error',
		Cancelled: 'preset-tonal-warning',
		Reset: 'preset-tonal-surface'
	};

	/** Human label for an operation, e.g. "mkdir demo" or "list folders". */
	function operationLabel(op: OperationView): string {
		return op.command === 'list' ? 'list folders' : `${op.command} ${op.args[0] ?? ''}`.trim();
	}

	/** Failure reason for a failed operation, otherwise null. */
	function operationReason(op: OperationView): string | null {
		return typeof op.state !== 'string' ? op.state.Failed.reason : null;
	}

	function submitCreate(event: SubmitEvent): void {
		event.preventDefault();
		const name = folderName.trim();
		if (!name) return;
		socket.mkdir(name);
		folderName = '';
	}

	function removeFolder(name: string): void {
		if (confirm(`Remove folder "${name}"? This deletes it from disk (empty folders only).`)) {
			socket.rmdir(name);
		}
	}
</script>

<main class="relative min-h-screen overflow-hidden bg-surface-950 text-surface-50">
	<!-- Ambient aurora glow for depth -->
	<div
		aria-hidden="true"
		class="pointer-events-none absolute -top-40 left-1/2 size-[36rem] -translate-x-1/2 rounded-full bg-primary-500/10 blur-[140px]"
	></div>

	<section class="relative mx-auto flex max-w-3xl flex-col px-6 py-16 sm:py-24">
		<div
			class="overflow-hidden rounded-container border border-surface-700/60 bg-surface-900/40 shadow-2xl backdrop-blur-xl"
		>
			<!-- Header -->
			<AppBar class="border-b border-surface-700/60 bg-transparent shadow-none">
				<AppBar.Toolbar class="grid grid-cols-[1fr_auto] items-center gap-4 px-8 py-6 sm:px-10">
					<AppBar.Headline>
						<p class="text-xs font-medium tracking-[0.2em] text-surface-400 uppercase">
							FSM experiment
						</p>
						<h1 class="mt-1 text-2xl font-semibold tracking-tight sm:text-3xl">
							folder operations console
						</h1>
					</AppBar.Headline>
					<AppBar.Trail>
						<span class="badge {CONN[socket.status].class} gap-1.5">
							<ConnIcon class="size-3.5" />
							{CONN[socket.status].label}
						</span>
					</AppBar.Trail>
				</AppBar.Toolbar>
			</AppBar>

			<!-- Indeterminate progress while the latest operation is running -->
			{#if kind === 'Running'}
				<Progress value={null}>
					<Progress.Track class="h-1 rounded-none bg-surface-800">
						<Progress.Range class="bg-primary-500" />
					</Progress.Track>
				</Progress>
			{/if}

			<div class="space-y-10 px-8 py-10 sm:px-10">
				<!-- Watched folder panel -->
				<section class="space-y-4">
					<header class="flex items-center justify-between gap-3">
						<div class="flex items-center gap-2">
							<Folder class="size-4 text-surface-400" />
							<h2 class="text-sm font-medium text-surface-300">Watched folder</h2>
							<span class="badge preset-tonal-surface text-xs">{socket.folders.length}</span>
						</div>
						<button
							type="button"
							onclick={() => socket.list()}
							disabled={!connected}
							class="btn btn-sm preset-tonal-surface gap-1.5 disabled:cursor-not-allowed disabled:opacity-50"
						>
							<RefreshCw class="size-3.5" />
							Refresh
						</button>
					</header>

					<!-- Add folder -->
					<form onsubmit={submitCreate} class="flex flex-col gap-3 sm:flex-row sm:items-end">
						<label class="flex-1 space-y-1.5">
							<span class="text-sm font-medium text-surface-300">Folder name</span>
							<input
								type="text"
								class="input"
								bind:value={folderName}
								required
								maxlength="64"
								pattern="[A-Za-z0-9._\-]+"
								title="Letters, digits, dot, dash and underscore only"
								placeholder="demo"
								disabled={!connected}
							/>
						</label>
						<button
							type="submit"
							disabled={!connected}
							class="btn preset-filled-primary-500 gap-2 disabled:cursor-not-allowed disabled:opacity-50"
						>
							<FolderPlus class="size-4" />
							Create folder
						</button>
					</form>

					<!-- Folder list -->
					<div
						class="overflow-hidden rounded-base border border-surface-700/60 bg-surface-950/40"
					>
						{#if socket.folders.length === 0}
							<p class="px-4 py-6 text-center text-sm text-surface-500 italic">
								No folders yet — create one above, or add one on disk and watch it appear.
							</p>
						{:else}
							<ul class="divide-y divide-surface-800">
								{#each socket.folders as folder (folder)}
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
											class="btn-icon btn-icon-sm preset-tonal-error disabled:cursor-not-allowed disabled:opacity-50"
										>
											<Trash2 class="size-4" />
										</button>
									</li>
								{/each}
							</ul>
						{/if}
					</div>
				</section>

				<hr class="border-surface-800" />

				<!-- Activity: latest-operation pipeline -->
				<div class="flex items-start">
					{#each pipeline as node, i (node.key)}
						{@const Icon = node.icon}
						{@const accent = ACCENT[node.accent]}
						<div class="flex w-24 shrink-0 flex-col items-center gap-2.5 text-center">
							<span
								class="grid size-12 place-items-center rounded-full transition-all duration-300
									{node.status === 'todo'
									? 'border border-surface-700 bg-surface-800/60 text-surface-500'
									: `${accent.fill} ${node.status === 'active' ? `ring-4 ${accent.ring}` : 'opacity-90'}`}"
							>
								<Icon
									class="size-5 {node.key === 'Running' && node.status === 'active'
										? 'animate-spin'
										: ''}"
								/>
							</span>
							<span
								class="text-xs font-medium {node.status === 'active'
									? `${accent.text} font-semibold`
									: node.status === 'done'
										? 'text-surface-200'
										: 'text-surface-500'}"
							>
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

				<!-- Current state banner -->
				<div
					class="flex items-center gap-4 rounded-base border-l-4 {ACCENT[heroAccent].border} {ACCENT[
						heroAccent
					].tonal} px-5 py-4"
				>
					<span class="grid size-11 shrink-0 place-items-center rounded-full {ACCENT[heroAccent].fill}">
						<HeroIcon class="size-5 {kind === 'Running' ? 'animate-spin' : ''}" />
					</span>
					<div class="min-w-0">
						<p class="text-sm font-semibold tracking-tight">{STATE_META[kind].label}</p>
						<p class="truncate text-sm text-surface-300">{heroDescription}</p>
					</div>
				</div>

				<!-- Operations history -->
				<section class="space-y-2.5">
					<header class="flex items-center gap-2 text-sm font-medium text-surface-400">
						<span>Recent operations</span>
						{#if socket.operations.length > 0}
							<span class="badge preset-tonal-surface text-xs">{socket.operations.length}</span>
						{/if}
					</header>
					{#if socket.operations.length === 0}
						<p class="text-sm text-surface-500 italic">No operations yet.</p>
					{:else}
						<ul class="space-y-1.5">
							{#each socket.operations as op (op.id)}
								{@const opKind = taskStateKind(op.state)}
								{@const reason = operationReason(op)}
								<li
									class="flex items-center justify-between gap-3 rounded-base border border-surface-800 bg-surface-950/40 px-3.5 py-2"
								>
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

				<!-- Task log (terminal) -->
				<section class="space-y-2.5">
					<header class="flex items-center gap-2 text-sm font-medium text-surface-400">
						<Terminal class="size-4" />
						<span>Task output</span>
						{#if socket.logs.length > 0}
							<span class="badge preset-tonal-surface text-xs">{socket.logs.length}</span>
						{/if}
					</header>
					<div
						class="overflow-hidden rounded-base border border-surface-700/60 bg-surface-950/70 shadow-inner"
					>
						<ul class="max-h-64 space-y-1 overflow-y-auto p-4 font-mono text-sm text-surface-300">
							{#if socket.logs.length === 0}
								<li class="text-surface-500 italic">Waiting for output…</li>
							{:else}
								{#each socket.logs as line, i (i)}
									<li class="flex gap-2">
										<span class="select-none text-primary-400">›</span>
										<span class="break-all">{line}</span>
									</li>
								{/each}
							{/if}
						</ul>
					</div>
				</section>

				<!-- Raw debug messages -->
				<details class="group text-sm">
					<summary
						class="flex cursor-pointer list-none items-center gap-1.5 text-surface-500 transition-colors select-none hover:text-surface-300"
					>
						<span class="transition-transform group-open:rotate-90">▸</span>
						Raw messages ({socket.messages.length})
					</summary>
					<ul
						class="mt-2 max-h-48 space-y-1 overflow-y-auto rounded-base border border-surface-700/40 bg-surface-950/50 p-3 font-mono text-xs text-surface-500"
					>
						{#each socket.messages as msg, i (i)}
							<li>{msg.unix_timestamp_us} [{msg.type}] {JSON.stringify(msg.payload)}</li>
						{/each}
					</ul>
				</details>
			</div>
		</div>
	</section>
</main>
