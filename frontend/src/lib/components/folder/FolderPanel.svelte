<script lang="ts">
	import { Folder, RefreshCw } from '@lucide/svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { WsReadyState } from '$lib/types/index.js';
	import FolderForm from './FolderForm.svelte';
	import FolderList from './FolderList.svelte';

	const connected = $derived(fsmSocket.status === WsReadyState.open);
</script>

<section class="space-y-4">
	<header class="flex items-center justify-between gap-3">
		<div class="flex items-center gap-2">
			<Folder class="size-4 text-surface-400" />
			<h2 class="text-sm font-medium text-surface-300">Watched folder</h2>
			<span class="badge preset-tonal-surface text-xs">{fsmSocket.folders.length}</span>
		</div>
		<button
			type="button"
			onclick={() => fsmSocket.list()}
			disabled={!connected}
			class="btn btn-sm preset-tonal-surface gap-1.5 disabled:cursor-not-allowed disabled:opacity-50"
		>
			<RefreshCw class="size-3.5" />
			Refresh
		</button>
	</header>

	<FolderForm {connected} />
	<FolderList {connected} />
</section>
