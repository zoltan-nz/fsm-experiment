<script lang="ts">
	import { fsmSocket } from '$lib/socket.svelte.js';
</script>

<details class="group text-sm">
	<summary class="flex cursor-pointer list-none items-center gap-1.5 text-surface-500 transition-colors select-none hover:text-surface-300">
		<span class="transition-transform group-open:rotate-90">▸</span>
		Raw messages ({fsmSocket.messages.length})
	</summary>
	<ul class="mt-2 max-h-48 space-y-1 overflow-y-auto rounded-base border border-surface-700/40 bg-surface-950/50 p-3 font-mono text-xs text-surface-500">
		{#each fsmSocket.messages as msg, i (i)}
			<li>{msg.unix_timestamp_us} [{msg.type}] {JSON.stringify(msg.payload)}</li>
		{/each}
	</ul>
</details>
