<script lang="ts">
	import { fsmSocket } from '$lib/socket.svelte.js';
	import { CONN } from '$lib/activity-display.js';

	const ConnIcon = $derived(CONN[fsmSocket.status].icon);
</script>

<span class="badge {CONN[fsmSocket.status].class} gap-1.5">
	<ConnIcon class="size-3.5 {CONN[fsmSocket.status].spin ? 'animate-spin' : ''}" />
	{CONN[fsmSocket.status].label}
</span>
