<script lang="ts">
	import type { SegmentedItem } from './types.ts';

	interface Props {
		items: SegmentedItem[];
		activeId: string;
		ariaLabel?: string;
		size?: 'sm' | 'md';
		class?: string;
		onSelect?: (id: string) => void;
	}

	let {
		items,
		activeId,
		ariaLabel = 'Tabs',
		size = 'md',
		class: className = '',
		onSelect = undefined
	}: Props = $props();

	const segmentBase = $derived(
		size === 'sm'
			? 'rounded-full px-3 py-1 text-center text-xs transition-colors whitespace-nowrap'
			: 'rounded-full px-4 py-1.5 text-center text-xs sm:text-sm transition-colors whitespace-nowrap'
	);
	const activeClass = $derived(`${segmentBase} bg-[var(--inv-bg)] font-bold text-[var(--inv-ink)]`);
	const inactiveClass = $derived(
		`${segmentBase} font-medium text-[var(--ink-muted)] hover:text-[var(--ink)]`
	);
</script>

<nav
	class="inline-grid auto-cols-fr grid-flow-col items-center rounded-full border border-[var(--border-strong)] bg-[var(--bg)] p-1 {className}"
	aria-label={ariaLabel}
>
	{#each items as item (item.id)}
		{@const isCurrent = activeId === item.id}
		{#if item.href}
			<!-- eslint-disable svelte/no-navigation-without-resolve -->
			<a
				href={item.href}
				aria-current={isCurrent ? 'page' : undefined}
				class={isCurrent ? activeClass : inactiveClass}
			>
				{item.label}
			</a>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{:else}
			<button
				type="button"
				onclick={() => onSelect?.(item.id)}
				aria-pressed={isCurrent}
				class="cursor-pointer {isCurrent ? activeClass : inactiveClass}"
			>
				{item.label}
			</button>
		{/if}
	{/each}
</nav>
