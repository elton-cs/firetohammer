<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from './Button.svelte';

	interface Props {
		title: string;
		subtitle?: string;
		backHref?: string;
		backLabel?: string;
		actions?: Snippet;
	}

	let {
		title,
		subtitle = undefined,
		backHref = undefined,
		backLabel = '← Back',
		actions = undefined
	}: Props = $props();
</script>

<div class="flex flex-wrap items-end justify-between gap-4 border-b border-[var(--border)] pb-4">
	<div class="flex flex-wrap items-center gap-3">
		{#if backHref}
			<Button variant="subtle" size="xs" href={backHref}>{backLabel}</Button>
		{/if}
		<div>
			<h1 class="text-xl font-bold tracking-wide uppercase">{title}</h1>
			{#if subtitle}
				<p class="mt-1 text-xs text-[var(--ink-muted)]">{subtitle}</p>
			{/if}
		</div>
	</div>

	{#if actions}
		<div class="flex flex-wrap items-center gap-2">
			{@render actions()}
		</div>
	{/if}
</div>
