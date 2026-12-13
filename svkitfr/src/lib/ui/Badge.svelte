<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		variant?: 'outline' | 'solid' | 'muted';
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
		outline: 'border-[var(--border-strong)] bg-[var(--bg)] text-[var(--ink)]',
		solid: 'border-[var(--border-ink)] bg-[var(--inv-bg)] text-[var(--inv-ink)]',
		muted: 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink-muted)]'
	};
</script>

<span
	{title}
	class="inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-bold tracking-wide uppercase {variantMap[
		variant
	]} {className}"
>
	{#if dot}
		<span
			class="inline-block h-1.5 w-1.5 rounded-full {variant === 'solid'
				? 'bg-[var(--inv-ink)]'
				: 'bg-[var(--ink)]'}"
		></span>
	{/if}
	{@render children()}
</span>
