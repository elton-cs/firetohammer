<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		variant?:
			'outline' | 'solid' | 'muted' | 'brand' | 'fire' | 'sky' | 'gold' | 'danger' | 'purple';
		dot?: boolean;
		title?: string;
		class?: string;
		children: Snippet;
	}

	let {
		variant = 'outline',
		dot = false,
		title = undefined,
		class: className = '',
		children
	}: Props = $props();

	const variantMap = {
		outline: 'badge-outline border-base-300 text-base-content',
		solid: 'badge-neutral',
		muted: 'badge-ghost text-base-content/70',
		brand: 'badge-soft badge-success',
		fire: 'badge-soft badge-secondary',
		sky: 'badge-soft badge-info',
		gold: 'badge-soft badge-warning',
		danger: 'badge-soft badge-error',
		purple: 'badge-soft badge-accent'
	};
</script>

<span
	{title}
	class="badge gap-1.5 font-bold tracking-wide whitespace-nowrap uppercase {variantMap[
		variant
	]} {className}"
>
	{#if dot}
		<span class="status bg-current status-xs" aria-hidden="true"></span>
	{/if}
	{@render children()}
</span>
