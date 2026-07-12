<script lang="ts">
	import { FolderPlus } from '@lucide/svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';

	const { connected }: { connected: boolean } = $props();

	let folderName = $state('');

	function submitCreate(event: SubmitEvent): void {
		event.preventDefault();
		const name = folderName.trim();
		if (!name) return;
		fsmSocket.mkdir(name);
		folderName = '';
	}
</script>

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
	<button type="submit" disabled={!connected} class="btn preset-filled-primary-500 gap-2 disabled:cursor-not-allowed disabled:opacity-50">
		<FolderPlus class="size-4" />
		Create folder
	</button>
</form>
