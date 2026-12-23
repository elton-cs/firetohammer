<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		id?: string;
		label: string;
		children: Snippet;
	}

	let { id = undefined, label, children }: Props = $props();
</script>

<fieldset class="fieldset p-0">
	<label
		for={id}
		class="label pb-1 text-xs font-bold tracking-wider text-base-content/65 uppercase"
	>
		{label}
	</label>
	{@render children()}
</fieldset>
