<script lang="ts">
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
	class="ui-stat-badge inline-flex h-[42px] items-center justify-between gap-1.5 rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--bg)] px-3 text-xs font-extrabold whitespace-nowrap text-[var(--ink)] sm:gap-2 sm:px-3.5 sm:text-sm {label
		? ''
		: 'min-w-0 sm:min-w-28'} {flip ? 'flex-row-reverse' : ''}"
	title={defaultTitle}
>
	<span class="sr-only">{defaultTitle}:</span>
	{#if icon === 'listeners'}
		<svg
			class="h-[18px] w-[18px] shrink-0 text-[var(--sky)]"
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			stroke-width="2.25"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<circle cx="9" cy="8" r="3.5" />
			<path d="M3 20c0-3.3 2.7-5 6-5s6 1.7 6 5" />
			<path d="M16 5.5a3.5 3.5 0 0 1 0 6.5" />
			<path d="M17.5 15.2c2 .5 3.5 2 3.5 4.8" />
		</svg>
	{:else if icon === 'listens'}
		<svg
			class="h-[18px] w-[18px] shrink-0 text-[var(--sky)]"
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			stroke-width="2.25"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<path
				d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3"
			/>
		</svg>
	{:else if icon === 'my-flames' || icon === 'our-fires'}
		<svg
			class="h-[18px] w-[18px] shrink-0 text-[var(--fire)]"
			viewBox="0 0 24 24"
			fill="currentColor"
			aria-hidden="true"
		>
			<path
				d="M12 2c.7 3.2 3.2 5.3 4.8 7.5 1.3 1.8 2.2 3.6 2.2 5.5a7 7 0 1 1-14 0c0-2.1.9-3.9 2.1-5.5.4 1.5 1.4 2.4 2.6 2.4 0-3.4 1.3-6.6 2.3-9.9Z"
			/>
		</svg>
	{:else}
		<svg
			class="h-[18px] w-[18px] shrink-0 {isFire ? 'text-[var(--fire)]' : 'text-[var(--sky)]'}"
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			stroke-width="2.25"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
			<path d="M19 10v2a7 7 0 0 1-14 0v-2" />
			<line x1="12" x2="12" y1="19" y2="22" />
		</svg>
	{/if}
	<span class="tabular-nums">
		{value !== null ? formatCount(value) : '—'}
		{#if total !== undefined}
			<span class="text-[var(--ink-muted)]">/{total !== null ? formatCount(total) : '—'}</span>
		{/if}
		{#if label}
			<span class="ml-1 text-xs font-bold text-[var(--ink-muted)]">{label}</span>
		{/if}
	</span>
</span>
