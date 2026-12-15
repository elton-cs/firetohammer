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
	class="inline-flex items-center justify-between gap-2 rounded-2xl border-2 border-b-4 border-[var(--border)] bg-[var(--bg)] px-3.5 py-2 text-sm font-extrabold text-[var(--ink)] {label
		? ''
		: 'min-w-20 sm:min-w-28'} {flip ? 'flex-row-reverse' : ''}"
	title={defaultTitle}
>
	<span class="sr-only">{defaultTitle}:</span>
	{#if icon === 'listeners'}
		<svg
			class="h-4 w-4 shrink-0 text-[var(--sky)]"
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
			class="h-4 w-4 shrink-0 text-[var(--sky)]"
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
	{:else if icon === 'my-flames'}
		<svg
			class="h-4 w-4 shrink-0 text-[var(--fire)]"
			viewBox="0 0 24 24"
			fill="currentColor"
			aria-hidden="true"
		>
			<path
				d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"
			/>
		</svg>
	{:else if icon === 'our-fires'}
		<svg
			class="h-4 w-4 shrink-0 text-[var(--fire)]"
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			stroke-width="2.25"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<path
				d="M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"
			/>
			<path d="m4 21 16-3" />
			<path d="m4 18 16 3" />
		</svg>
	{:else}
		<svg
			class="h-4 w-4 shrink-0 {isFire ? 'text-[var(--fire)]' : 'text-[var(--sky)]'}"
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
