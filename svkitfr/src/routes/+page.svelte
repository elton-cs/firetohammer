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

<main class="hero min-h-dvh px-4 py-12 text-base-content sm:px-6">
	<div class="hero-content mx-auto w-full max-w-2xl flex-col p-0 text-center">
		<div
			class="animate-float mb-2 flex h-20 w-20 items-center justify-center rounded-box bg-secondary text-secondary-content shadow-md"
			aria-hidden="true"
		>
			<Flame class="h-11 w-11" fill="currentColor" strokeWidth={1.75} />
		</div>

		<h1
			class="ui-landing-title text-4xl font-extrabold tracking-tight uppercase sm:text-5xl md:text-6xl"
		>
			Fire to Hammer
		</h1>

		<Card elevated padding="lg" class="mt-4 w-full text-left">
			<p class="ui-quote text-base leading-relaxed font-bold text-base-content sm:text-lg">
				&ldquo;Does not my word burn like fire?&rdquo; says the LORD. &ldquo;Is it not like a mighty
				hammer that smashes a rock to pieces?&rdquo;
			</p>
			<p class="mt-2 text-xs font-extrabold tracking-wider text-secondary uppercase">
				Jeremiah 23:29 (NLT)
			</p>
		</Card>

		{#if stats}
			<Card padding="md" class="mt-1 w-full">
				<div class="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs font-extrabold">
					<span class="tracking-wide text-base-content/75 uppercase">
						Global Bible Fire Coverage
					</span>
					<span class="text-secondary tabular-nums">
						{stats.recorded_verses.toLocaleString()} / {stats.total_verses.toLocaleString()} verses ({coverageLabel})
					</span>
				</div>
				<progress
					class="progress h-3.5 w-full progress-secondary"
					value={Math.max(coveragePct, stats.recorded_verses > 0 ? 2 : 0)}
					max="100"
				></progress>
			</Card>
		{/if}

		<div class="mt-4">
			<Button variant="fire" size="lg" href={resolve('/live')}>START LISTENING</Button>
		</div>
	</div>
</main>
