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

<div
	class="flex flex-col gap-4 border-b-2 border-[var(--border)] pb-4 sm:flex-row sm:items-end sm:justify-between"
>
	<div class="flex flex-wrap items-center gap-3">
		{#if backHref}
			<Button variant="subtle" size="xs" href={backHref}>{backLabel}</Button>
		{/if}
		<div>
			<h1 class="text-xl font-extrabold tracking-wide uppercase sm:text-2xl">{title}</h1>
			{#if subtitle}
				<p class="mt-1 text-xs font-semibold text-[var(--ink-muted)] sm:text-sm">{subtitle}</p>
			{/if}
		</div>
	</div>

	{#if actions}
		<div class="flex w-full flex-wrap items-center gap-2 sm:w-auto sm:justify-end">
			{@render actions()}
		</div>
	{/if}
</div>
