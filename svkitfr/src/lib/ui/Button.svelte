<script lang="ts">
	import type { Snippet } from 'svelte';

	type Variant = 'primary' | 'outline' | 'subtle' | 'danger' | 'fire' | 'sky';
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
		'ui-btn duo-press inline-flex shrink-0 cursor-pointer items-center justify-center gap-2 border border-[var(--border)] text-center font-extrabold tracking-wide transition-[transform,background-color,border-color,color,box-shadow,filter] disabled:cursor-not-allowed disabled:opacity-45 disabled:active:scale-100';

	const sizeMap: Record<Size, string> = {
		xs: 'min-h-8 rounded-[var(--radius-ui)] px-3 py-1 text-xs',
		sm: 'min-h-9 rounded-[var(--radius-ui)] px-4 py-1.5 text-xs',
		md: 'min-h-[42px] rounded-[var(--radius-ui)] px-5 py-2 text-sm',
		lg: 'min-h-13 rounded-[var(--radius-ui)] px-8 py-3 text-base'
	};

	const circleSizeMap: Record<Size, string> = {
		xs: 'h-8 w-8 rounded-[var(--radius-ui)] text-xs',
		sm: 'h-10 w-10 rounded-[var(--radius-ui)] text-xs',
		md: 'h-12 w-12 rounded-[var(--radius-ui)] text-sm',
		lg: 'h-16 w-16 rounded-[var(--radius-ui)] text-base'
	};

	const resolvedVariant = $derived<Variant>(active ? 'fire' : variant);

	const variantMap: Record<Variant, string> = {
		primary:
			'ui-btn-primary bg-[var(--brand)] text-[var(--brand-ink)] hover:bg-[var(--brand-hover)]',
		fire: 'ui-btn-fire bg-[var(--fire)] text-white hover:bg-[var(--fire-hover)]',
		sky: 'ui-btn-sky bg-[var(--sky)] text-white hover:bg-[var(--sky-hover)]',
		outline: 'ui-btn-outline bg-[var(--bg)] text-[var(--ink)] hover:bg-[var(--surface-hover)]',
		subtle:
			'ui-btn-subtle bg-[var(--surface)] text-[var(--ink-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink)]',
		danger: 'ui-btn-danger bg-[var(--accent-rec)] text-white hover:brightness-105'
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
