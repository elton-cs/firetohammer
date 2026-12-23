<script lang="ts">
	import { Flame, Headphones, Mic, Users } from '@lucide/svelte';

	type BadgeIcon = 'listeners' | 'recordings' | 'listens' | 'my-flames' | 'our-fires';

	interface Props {
		icon: BadgeIcon;
		value: number | null;
		total?: number | null;
		label?: string;
		flip?: boolean;
		title?: string;
	}

	let {
		icon,
		value,
		total = undefined,
		label = undefined,
		flip = false,
		title = undefined
	}: Props = $props();

	/** Compact count: 999 -> '999', 1000 -> '1k', 1500 -> '1.5k', 999999 -> '1m'. */
	function formatCount(n: number): string {
		if (n < 1000) return String(n);
		const trim = (v: number) => String(Math.round(v * 10) / 10);
		if (n < 1_000_000) {
			const thousands = Math.round((n / 1000) * 10) / 10;
			if (thousands < 1000) return `${trim(thousands)}k`;
		}
		return `${trim(n / 1_000_000)}m`;
	}

	const isFire = $derived(icon === 'my-flames' || icon === 'our-fires' || icon === 'recordings');

	const defaultTitle = $derived.by(() => {
		if (title) return title;
		switch (icon) {
			case 'listeners':
			case 'listens':
				return 'Listens';
			case 'my-flames':
			case 'our-fires':
			case 'recordings':
				return 'Fires';
		}
	});
</script>

<span
	class="badge h-10 justify-between gap-1.5 border-base-300 bg-base-100 px-3 text-xs badge-lg font-extrabold whitespace-nowrap text-base-content shadow-xs sm:gap-2 sm:px-3.5 sm:text-sm {label
		? ''
		: 'min-w-0 sm:min-w-28'} {flip ? 'flex-row-reverse' : ''}"
	title={defaultTitle}
>
	<span class="sr-only">{defaultTitle}:</span>
	{#if icon === 'listeners'}
		<Users class="h-[18px] w-[18px] shrink-0 text-info" strokeWidth={2.25} aria-hidden="true" />
	{:else if icon === 'listens'}
		<Headphones
			class="h-[18px] w-[18px] shrink-0 text-info"
			strokeWidth={2.25}
			aria-hidden="true"
		/>
	{:else if icon === 'my-flames' || icon === 'our-fires'}
		<Flame
			class="h-[18px] w-[18px] shrink-0 text-secondary"
			fill="currentColor"
			strokeWidth={2}
			aria-hidden="true"
		/>
	{:else}
		<Mic
			class="h-[18px] w-[18px] shrink-0 {isFire ? 'text-secondary' : 'text-info'}"
			strokeWidth={2.25}
			aria-hidden="true"
		/>
	{/if}
	<span class="tabular-nums">
		{value !== null ? formatCount(value) : '—'}
		{#if total !== undefined}
			<span class="text-base-content/55">/{total !== null ? formatCount(total) : '—'}</span>
		{/if}
		{#if label}
			<span class="ml-1 text-xs font-bold text-base-content/60">{label}</span>
		{/if}
	</span>
</span>
