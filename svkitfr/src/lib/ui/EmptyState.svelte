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
	<div role="alert" class="alert alert-vertical alert-soft p-6 text-center alert-error">
		<p class="text-sm font-bold">{message}</p>
		{#if actionLabel && (onAction || actionHref)}
			<Button variant="danger" size="sm" href={actionHref} onclick={onAction}>
				{actionLabel}
			</Button>
		{/if}
	</div>
{:else if variant === 'muted'}
	<div
		class="flex items-center justify-center gap-2.5 py-8 text-center text-sm font-semibold text-base-content/60"
	>
		<span class="loading loading-sm loading-spinner" aria-hidden="true"></span>
		<span>{message}</span>
	</div>
{:else}
	<Card padding="lg" elevated class="flex flex-col items-center justify-center gap-4 text-center">
		<p class="max-w-md text-sm font-semibold text-base-content/65">{message}</p>
		{#if actionLabel && (onAction || actionHref)}
			<Button variant="primary" size="md" href={actionHref} onclick={onAction}>
				{actionLabel}
			</Button>
		{/if}
	</Card>
{/if}
