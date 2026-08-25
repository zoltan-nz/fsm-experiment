<script lang="ts">
	import { FilePlus, FolderPlus } from '@lucide/svelte';
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { joinPath } from '$lib/entry-path.js';

	type EntryFormProps = { path: string; connected: boolean };
	const { path, connected }: EntryFormProps = $props();

	let name = $state('');
	let kind = $state<'dir' | 'file'>('dir');

	function submitCreate(event: SubmitEvent): void {
		event.preventDefault();
		const trimmed = name.trim();
		if (!trimmed) return;

		// The name is created inside the currently-browsed directory.
		const target = joinPath(path, trimmed);
		if (kind === 'dir') {
			fsmSocket.mkdir(target);
		} else {
			fsmSocket.touch(target);
		}
		name = '';
	}
</script>

<form onsubmit={submitCreate} class="flex flex-col gap-3 sm:flex-row sm:items-end">
	<!-- Dir/File segmented toggle -->
	<div class="flex rounded-base border border-surface-700/60 p-0.5" role="group" aria-label="Entry kind">
		<button
			type="button"
			onclick={() => (kind = 'dir')}
			aria-pressed={kind === 'dir'}
			class="btn gap-1.5 btn-sm {kind === 'dir' ? 'preset-filled-primary-500' : 'preset-tonal-surface'}"
		>
			<FolderPlus class="size-4" />
			Folder
		</button>
		<button
			type="button"
			onclick={() => (kind = 'file')}
			aria-pressed={kind === 'file'}
			class="btn gap-1.5 btn-sm {kind === 'file' ? 'preset-filled-primary-500' : 'preset-tonal-surface'}"
		>
			<FilePlus class="size-4" />
			File
		</button>
	</div>

	<label class="flex-1 space-y-1.5">
		<span class="text-sm font-medium text-surface-300">{kind === 'dir' ? 'Folder' : 'File'} name</span>
		<input
			type="text"
			class="input"
			bind:value={name}
			required
			maxlength="64"
			pattern="[A-Za-z0-9._\-]+"
			title="Letters, digits, dot, dash and underscore only"
			placeholder={kind === 'dir' ? 'demo' : 'notes.txt'}
			disabled={!connected}
		/>
	</label>

	<button type="submit" disabled={!connected} class="btn gap-2 preset-filled-primary-500 disabled:cursor-not-allowed disabled:opacity-50">
		{#if kind === 'dir'}
			<FolderPlus class="size-4" />
			Create folder
		{:else}
			<FilePlus class="size-4" />
			Create file
		{/if}
	</button>
</form>
