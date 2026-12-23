<script lang="ts">
	import Button from './Button.svelte';
	import Card from './Card.svelte';

	interface Props {
		message: string;
		variant?: 'muted' | 'error' | 'card';
		actionLabel?: string;
		actionHref?: string;
		onAction?: () => void;
	}

	let {
		message,
		variant = 'card',
		actionLabel = undefined,
		actionHref = undefined,
		onAction = undefined
	}: Props = $props();
</script>

{#if variant === 'error'}
	<div
		role="alert"
		class="ui-alert-error flex flex-col items-center justify-center gap-4 rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--accent-rec-soft)] p-6 text-center"
	>
		<p class="text-sm font-bold text-[var(--accent-rec)]">{message}</p>
		{#if actionLabel && (onAction || actionHref)}
			<Button variant="danger" size="sm" href={actionHref} onclick={onAction}>
				{actionLabel}
			</Button>
		{/if}
	</div>
{:else if variant === 'muted'}
	<p class="py-6 text-center text-sm font-semibold text-[var(--ink-muted)]">{message}</p>
{:else}
	<Card padding="lg" elevated class="flex flex-col items-center justify-center gap-4 text-center">
		<p class="max-w-md text-sm font-semibold text-[var(--ink-muted)]">{message}</p>
		{#if actionLabel && (onAction || actionHref)}
			<Button variant="primary" size="md" href={actionHref} onclick={onAction}>
				{actionLabel}
			</Button>
		{/if}
	</Card>
{/if}
