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

	const sizeClass = $derived(size === 'sm' ? 'tabs-sm' : 'tabs-md');
	const itemBase = $derived(
		size === 'sm'
			? 'tab flex-1 px-2.5 text-[11px] font-bold tracking-wide whitespace-nowrap sm:px-3 sm:text-xs'
			: 'tab flex-1 px-2.5 text-[11px] font-bold tracking-wide whitespace-nowrap sm:px-4 sm:text-sm'
	);
	const activeExtra =
		'tab-active ![--tab-bg:var(--color-secondary)] !text-secondary-content font-extrabold';
</script>

<nav
	class="tabs-box tabs flex-nowrap border border-base-300 bg-base-200 {sizeClass} {className}"
	aria-label={ariaLabel}
>
	{#each items as item (item.id)}
		{@const isCurrent = activeId === item.id}
		{#if item.href}
			<!-- eslint-disable svelte/no-navigation-without-resolve -->
			<a
				href={item.href}
				aria-current={isCurrent ? 'page' : undefined}
				class="{itemBase} {isCurrent ? activeExtra : ''}"
			>
				{item.label}
			</a>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{:else}
			<button
				type="button"
				onclick={() => onSelect?.(item.id)}
				aria-pressed={isCurrent}
				class="{itemBase} {isCurrent ? activeExtra : ''}"
			>
				{item.label}
			</button>
		{/if}
	{/each}
</nav>
