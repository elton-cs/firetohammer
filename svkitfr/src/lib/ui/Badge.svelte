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
		outline: 'border-[var(--border-strong)] bg-[var(--bg)] text-[var(--ink)]',
		solid: 'border-[var(--border-ink)] bg-[var(--inv-bg)] text-[var(--inv-ink)]',
		muted: 'border-[var(--border)] bg-[var(--surface)] text-[var(--ink-muted)]',
		brand:
			'border-[var(--brand)] bg-[var(--brand-soft)] text-[var(--brand-lip)] dark:text-[var(--brand)]',
		fire: 'border-[var(--fire)] bg-[var(--fire-soft)] text-[var(--fire-lip)] dark:text-[var(--fire)]',
		sky: 'border-[var(--sky)] bg-[var(--sky-soft)] text-[var(--sky-lip)] dark:text-[var(--sky)]',
		gold: 'border-[var(--gold)] bg-[var(--gold-soft)] text-[var(--gold-lip)] dark:text-[var(--gold)]',
		danger: 'border-[var(--accent-rec)] bg-[var(--accent-rec-soft)] text-[var(--accent-rec)]',
		purple:
			'border-[var(--purple)] bg-[var(--purple-soft)] text-[var(--purple-lip)] dark:text-[var(--purple)]'
	};
</script>

<span
	{title}
	class="inline-flex items-center gap-1.5 rounded-xl border-2 px-2.5 py-1 text-xs font-extrabold tracking-wide whitespace-nowrap uppercase {variantMap[
		variant
	]} {className}"
>
	{#if dot}
		<span
			class="inline-block h-2 w-2 rounded-full {variant === 'solid'
				? 'bg-[var(--inv-ink)]'
				: 'bg-current'}"
		></span>
	{/if}
	{@render children()}
</span>
