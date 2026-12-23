<script lang="ts">
	import { Flame } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { Button, Card } from '#lib/ui/index.ts';

	const stats = $derived(statsState.stats);
	const coveragePct = $derived.by(() => {
		if (!stats || stats.total_verses <= 0) return 0;
		return Math.min(100, (stats.recorded_verses / stats.total_verses) * 100);
	});
	const coverageLabel = $derived.by(() => {
		if (coveragePct === 0) return '0%';
		if (coveragePct < 0.1) return `${coveragePct.toFixed(2)}%`;
		return `${coveragePct.toFixed(1)}%`;
	});
</script>

<svelte:head>
	<title>FIRE TO HAMMER</title>
</svelte:head>

<main
	class="ui-landing-hero relative flex min-h-dvh flex-col items-center justify-center bg-[var(--bg)] px-4 py-12 text-center text-[var(--ink)] sm:px-6"
>
	<div class="mx-auto flex w-full max-w-2xl flex-col items-center">
		<div
			class="ui-logo-mark animate-float mb-6 flex h-20 w-20 items-center justify-center rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--fire)] text-white"
			aria-hidden="true"
		>
			<Flame class="h-11 w-11" fill="currentColor" strokeWidth={1.75} />
		</div>

		<h1
			class="ui-landing-title text-4xl font-extrabold tracking-tight uppercase sm:text-5xl md:text-6xl"
		>
			Fire to Hammer
		</h1>

		<Card elevated padding="lg" class="mt-8 w-full !p-5 text-left sm:!p-7">
			<p class="ui-landing-quote text-base leading-relaxed font-bold text-[var(--ink)] sm:text-lg">
				&ldquo;Does not my word burn like fire?&rdquo; says the LORD. &ldquo;Is it not like a mighty
				hammer that smashes a rock to pieces?&rdquo;
			</p>
			<p class="mt-2 text-xs font-extrabold tracking-wider text-[var(--fire)] uppercase">
				Jeremiah 23:29 (NLT)
			</p>
		</Card>

		{#if stats}
			<Card padding="md" class="mt-5 w-full bg-[var(--surface)]">
				<div class="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs font-extrabold">
					<span class="tracking-wide text-[var(--ink-secondary)] uppercase">
						Global Bible Fire Coverage
					</span>
					<span class="text-[var(--fire)] tabular-nums">
						{stats.recorded_verses.toLocaleString()} / {stats.total_verses.toLocaleString()} verses ({coverageLabel})
					</span>
				</div>
				<div class="ui-progress-track !h-4">
					<div
						class="ui-progress-fill !bg-[var(--fire)]"
						style:width="{Math.max(coveragePct, stats.recorded_verses > 0 ? 2 : 0)}%"
					></div>
				</div>
			</Card>
		{/if}

		<div class="mt-8">
			<Button variant="fire" size="lg" href={resolve('/live')}>START LISTENING</Button>
		</div>
	</div>
</main>
