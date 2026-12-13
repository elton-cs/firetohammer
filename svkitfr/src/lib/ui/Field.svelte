<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		id?: string;
		label: string;
		children: Snippet;
	}

	let { id = undefined, label, children }: Props = $props();
</script>

<div>
	<label for={id} class="ui-label mb-1.5 block">
		{label}
	</label>
	{@render children()}
</div>
