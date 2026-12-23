<script lang="ts">
	import type { Snippet } from 'svelte';

	type Variant = 'primary' | 'outline' | 'subtle' | 'ghost' | 'danger' | 'fire' | 'sky';
	type Size = 'xs' | 'sm' | 'md' | 'lg';

	interface Props {
		variant?: Variant;
		size?: Size;
		circle?: boolean;
		square?: boolean;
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
		square = false,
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

	const sizeMap: Record<Size, string> = {
		xs: 'btn-xs',
		sm: 'btn-sm',
		md: 'btn-md',
		lg: 'btn-lg'
	};

	const resolvedVariant = $derived<Variant>(active ? 'fire' : variant);

	const variantMap: Record<Variant, string> = {
		primary: 'btn-primary',
		fire: 'btn-secondary',
		sky: 'btn-info',
		outline: 'bg-base-100 border-base-300 text-base-content hover:bg-base-200',
		subtle: '',
		ghost: 'btn-ghost',
		danger: 'btn-error'
	};

	const shapeClass = $derived(circle ? 'btn-circle' : square ? 'btn-square' : '');

	const classes = $derived(
		`btn font-bold tracking-wide ${sizeMap[size]} ${shapeClass} ${variantMap[resolvedVariant]} ${className}`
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
