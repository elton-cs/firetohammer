<script lang="ts">
	interface Props {
		icon: 'listeners' | 'recordings';
		value: number | null;
		flip?: boolean;
	}

	let { icon, value, flip = false }: Props = $props();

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
</script>

<span
	class="inline-flex min-w-20 items-center justify-between gap-1.5 rounded-full border border-[var(--border-strong)] bg-[var(--bg)] px-3 py-2 text-sm font-bold text-[var(--ink)] sm:min-w-28 {flip
		? 'flex-row-reverse'
		: ''}"
	title={icon === 'listeners' ? 'Active listeners' : 'Recordings for this verse'}
>
	{#if icon === 'listeners'}
		<span class="sr-only">Active listeners:</span>
		<svg
			class="h-4 w-4 shrink-0"
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			stroke-width="2"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<circle cx="9" cy="8" r="3.5" />
			<path d="M3 20c0-3.3 2.7-5 6-5s6 1.7 6 5" />
			<path d="M16 5.5a3.5 3.5 0 0 1 0 6.5" />
			<path d="M17.5 15.2c2 .5 3.5 2 3.5 4.8" />
		</svg>
	{:else}
		<span class="sr-only">Recordings for this verse:</span>
		<svg
			class="h-4 w-4 shrink-0"
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			stroke-width="2"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<rect x="9" y="2" width="6" height="12" rx="3" />
			<path d="M5 10a7 7 0 0 0 14 0" />
			<path d="M12 19v3" />
		</svg>
	{/if}
	<span class="shrink-0">{value === null ? '–' : formatCount(value)}</span>
</span>
