<script lang="ts">
	import './layout.css';
	import favicon from '$lib/assets/favicon.svg';
	import { AppBar, Progress } from '@skeletonlabs/skeleton-svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { taskStateKind } from '$lib/task-state.js';
	import ConnectionBadge from '$lib/components/ConnectionBadge.svelte';
	import ActivityFeed from '$lib/components/activity/ActivityFeed.svelte';

	const { children } = $props();

	// Drives the indeterminate top progress bar — shown whenever the latest
	// operation is mid-flight, regardless of which route is on screen.
	const kind = $derived(fsmSocket.operations[0] ? taskStateKind(fsmSocket.operations[0].state) : 'Pending');
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<main class="relative min-h-screen overflow-hidden bg-surface-950 text-surface-50">
	<!-- Ambient aurora glow for depth -->
	<div aria-hidden="true" class="pointer-events-none absolute -top-40 left-1/2 size-[36rem] -translate-x-1/2 rounded-full bg-primary-500/10 blur-[140px]"></div>

	<section class="relative mx-auto flex max-w-3xl flex-col px-6 py-16 sm:py-24">
		<div class="overflow-hidden rounded-container border border-surface-700/60 bg-surface-900/40 shadow-2xl backdrop-blur-xl">
			<!-- Header -->
			<AppBar class="border-b border-surface-700/60 bg-transparent shadow-none">
				<AppBar.Toolbar class="grid grid-cols-[1fr_auto] items-center gap-4 px-8 py-6 sm:px-10">
					<AppBar.Headline>
						<p class="text-xs font-medium tracking-[0.2em] text-surface-400 uppercase">FSM experiment</p>
						<h1 class="mt-1 text-2xl font-semibold tracking-tight sm:text-3xl">folder operations console</h1>
					</AppBar.Headline>
					<AppBar.Trail>
						<ConnectionBadge />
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
				{@render children()}

				<hr class="border-surface-800" />

				<ActivityFeed />
			</div>
		</div>
	</section>
</main>
