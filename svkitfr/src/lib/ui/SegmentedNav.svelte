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
			? 'min-w-0 rounded-xl px-2 py-1.5 text-center text-[11px] sm:px-3 sm:text-xs transition-all whitespace-nowrap'
			: 'min-w-0 rounded-xl px-2 py-2 text-center text-[11px] sm:px-3.5 sm:text-sm transition-all whitespace-nowrap'
	);
	const activeClass = $derived(
		`${segmentBase} border-2 border-[var(--fire)] bg-[var(--fire-soft)] font-extrabold text-[var(--fire-lip)] dark:text-[var(--fire)]`
	);
	const inactiveClass = $derived(
		`${segmentBase} border-2 border-transparent font-bold text-[var(--ink-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink)]`
	);
</script>

<nav
	class="inline-grid auto-cols-fr grid-flow-col items-center gap-1 rounded-2xl border-2 border-b-4 border-[var(--border)] bg-[var(--bg)] p-1 {className}"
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
