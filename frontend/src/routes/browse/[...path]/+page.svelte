<script lang="ts">
	import FolderPanel from '$lib/components/folder/FolderPanel.svelte';

	const { data }: { data: { path: string } } = $props();
</script>

<FolderPanel path={data.path} />
