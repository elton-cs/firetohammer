<script lang="ts">
	import type { Snippet } from 'svelte';

	type Variant = 'primary' | 'outline' | 'subtle' | 'danger';
	type Size = 'xs' | 'sm' | 'md' | 'lg';

	interface Props {
		variant?: Variant;
		size?: Size;
		circle?: boolean;
		active?: boolean;
		href?: string;
		type?: 'button' | 'submit' | 'reset';
		disabled?: boolean;
		class?: string;
		ariaLabel?: string;
		ariaPressed?: boolean;
		title?: string;
		onclick?: (e: MouseEvent) => void;
		children: Snippet;
	}

	let {
		variant = 'outline',
		size = 'md',
		circle = false,
		active = false,
		href = undefined,
		type = 'button',
		disabled = false,
		class: className = '',
		ariaLabel = undefined,
		ariaPressed = undefined,
		title = undefined,
		onclick = undefined,
		children
	}: Props = $props();

	const base =
		'inline-flex shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-full border font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-40';

	const sizeMap: Record<Size, string> = {
		xs: 'px-2.5 py-1 text-xs',
		sm: 'px-3.5 py-1.5 text-xs',
		md: 'px-5 py-2 text-sm',
		lg: 'px-8 py-3 text-base'
	};

	const circleSizeMap: Record<Size, string> = {
		xs: 'h-7 w-7 text-xs',
		sm: 'h-9 w-9 text-xs',
		md: 'h-11 w-11 text-sm',
		lg: 'h-14 w-14 text-base'
	};

	const resolvedVariant = $derived<Variant>(active ? 'primary' : variant);

	const variantMap: Record<Variant, string> = {
		primary:
			'border-[var(--border-ink)] bg-[var(--inv-bg)] text-[var(--inv-ink)] hover:border-[var(--inv-hover)] hover:bg-[var(--inv-hover)]',
		outline:
			'border-[var(--border-strong)] bg-[var(--bg)] text-[var(--ink)] hover:border-[var(--border-ink)]',
		subtle:
			'border-[var(--border-strong)] bg-[var(--bg)] text-[var(--ink-muted)] hover:border-[var(--border-ink)] hover:text-[var(--ink)]',
		danger: 'border-[var(--accent-rec)] bg-[var(--accent-rec)] text-white hover:opacity-90'
	};

	const classes = $derived(
		`${base} ${circle ? circleSizeMap[size] : sizeMap[size]} ${variantMap[resolvedVariant]} ${className}`
	);
</script>

{#if href}
	<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
	<a {href} class={classes} aria-label={ariaLabel} {title} {onclick}>
		{@render children()}
	</a>
{:else}
	<button
		{type}
		{disabled}
		class={classes}
		aria-label={ariaLabel}
		aria-pressed={ariaPressed}
		{title}
		{onclick}
	>
		{@render children()}
	</button>
{/if}
