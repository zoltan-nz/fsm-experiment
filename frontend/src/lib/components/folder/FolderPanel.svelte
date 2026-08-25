<script lang="ts">
	import { Folder, RefreshCw } from '@lucide/svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { WsReadyState } from '$lib/types/index.js';
	import Breadcrumbs from './Breadcrumbs.svelte';
	import EntryForm from './EntryForm.svelte';
	import EntryList from './EntryList.svelte';

	// The directory this panel shows; "" is the watched root.
	const { path = '' }: { path?: string } = $props();

	const connected = $derived(fsmSocket.status === WsReadyState.open);
	const count = $derived((fsmSocket.entries[path] ?? []).length);

	// Request this directory's listing whenever the path changes or the socket
	// (re)connects — so deep links and reconnects both fetch the right directory.
	$effect(() => {
		if (fsmSocket.status === WsReadyState.open) {
			fsmSocket.list(path);
		}
	});
</script>

<section class="space-y-4">
	<header class="flex items-center justify-between gap-3">
		<div class="flex items-center gap-2">
			<Folder class="size-4 text-surface-400" />
			<h2 class="text-sm font-medium text-surface-300">Watched folder</h2>
			<span class="badge preset-tonal-surface text-xs">{count}</span>
		</div>
		<button
			type="button"
			onclick={() => fsmSocket.list(path)}
			disabled={!connected}
			class="btn gap-1.5 preset-tonal-surface btn-sm disabled:cursor-not-allowed disabled:opacity-50"
		>
			<RefreshCw class="size-3.5" />
			Refresh
		</button>
	</header>

	<Breadcrumbs {path} />

	<EntryForm {path} {connected} />
	<EntryList {path} {connected} />
</section>
