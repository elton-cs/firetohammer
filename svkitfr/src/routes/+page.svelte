<script lang="ts">
	import { resolve } from '$app/paths';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { Badge, Button, Card } from '#lib/ui/index.ts';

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
	<title>FIRE TO HAMMER — Global Bible Audio</title>
</svelte:head>

<main
	class="flex min-h-dvh flex-col items-center justify-center bg-[var(--bg)] px-4 py-12 text-center text-[var(--ink)] sm:px-6"
>
	<div class="mx-auto flex w-full max-w-3xl flex-col items-center">
		<div
			class="animate-float mb-6 flex h-20 w-20 items-center justify-center rounded-3xl border-2 border-b-4 border-[var(--fire-lip)] bg-[var(--fire)] text-white shadow-md"
			aria-hidden="true"
		>
			<svg class="h-11 w-11" viewBox="0 0 24 24" fill="currentColor">
				<path
					d="M12 2c.7 3.2 3.2 5.3 4.8 7.5 1.3 1.8 2.2 3.6 2.2 5.5a7 7 0 1 1-14 0c0-2.1.9-3.9 2.1-5.5.4 1.5 1.4 2.4 2.6 2.4 0-3.4 1.3-6.6 2.3-9.9Z"
				/>
			</svg>
		</div>

		<Badge variant="fire" dot class="mb-4">Global Shared Bible Audio</Badge>

		<h1 class="text-4xl font-extrabold tracking-tight uppercase sm:text-5xl md:text-6xl">
			Fire to Hammer
		</h1>

		<p class="mt-3 max-w-xl text-base font-semibold text-[var(--ink-secondary)] sm:text-lg">
			Listen together with believers worldwide, follow along verse by verse, and lend your voice to
			light up every verse of Scripture.
		</p>

		<Card
			elevated
			padding="md"
			class="mt-7 w-full max-w-2xl border-l-4 border-l-[var(--fire)] text-left"
		>
			<p class="text-base leading-relaxed font-bold text-[var(--ink)] sm:text-lg">
				&ldquo;Does not my word burn like fire?&rdquo; says the LORD. &ldquo;Is it not like a mighty
				hammer that smashes a rock to pieces?&rdquo;
			</p>
			<p class="mt-2 text-xs font-extrabold tracking-wider text-[var(--fire)] uppercase">
				Jeremiah 23:29 (NLT)
			</p>
		</Card>

		{#if stats}
			<Card padding="md" class="mt-5 w-full max-w-2xl bg-[var(--surface)]">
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
				<div
					class="mt-3 flex flex-wrap items-center justify-center gap-4 text-xs font-bold text-[var(--ink-muted)]"
				>
					<span class="inline-flex items-center gap-1.5">
						<span class="h-2 w-2 animate-pulse rounded-full bg-[var(--brand)]"></span>
						<strong class="text-[var(--ink)] tabular-nums">{stats.online_users}</strong> listening now
					</span>
					<span>•</span>
					<span>
						<strong class="text-[var(--ink)] tabular-nums">
							{stats.total_recordings.toLocaleString()}
						</strong>
						voices recorded
					</span>
					<span>•</span>
					<span>
						<strong class="text-[var(--ink)] tabular-nums">
							{stats.total_listens.toLocaleString()}
						</strong>
						verses heard
					</span>
				</div>
			</Card>
		{/if}

		<div class="mt-8 flex w-full max-w-md flex-col gap-3 sm:flex-row">
			<Button variant="primary" size="lg" href={resolve('/live')} class="flex-1">
				START LISTENING
			</Button>
			<Button variant="fire" size="lg" href={resolve('/record')} class="flex-1">
				RECORD A VERSE
			</Button>
		</div>

		<a
			href={resolve('/read')}
			class="mt-4 text-xs font-extrabold tracking-wider text-[var(--sky)] uppercase hover:underline"
		>
			Or browse all 66 books →
		</a>

		<div class="mt-10 grid w-full grid-cols-1 gap-3 text-left sm:grid-cols-3">
			<Card padding="sm" class="bg-[var(--surface)]">
				<div class="mb-1 text-lg" aria-hidden="true">🎧</div>
				<h2 class="text-sm font-extrabold uppercase">Listen Together</h2>
				<p class="mt-1 text-xs font-semibold text-[var(--ink-muted)]">
					Sync into one shared global stream from Genesis to Revelation with live word highlighting.
				</p>
			</Card>
			<Card padding="sm" class="bg-[var(--surface)]">
				<div class="mb-1 text-lg" aria-hidden="true">🎙️</div>
				<h2 class="text-sm font-extrabold uppercase">Speak &amp; Light Fires</h2>
				<p class="mt-1 text-xs font-semibold text-[var(--ink-muted)]">
					Pick an unrecorded verse, read it clearly in under 60 seconds, and earn +35 XP.
				</p>
			</Card>
			<Card padding="sm" class="bg-[var(--surface)]">
				<div class="mb-1 text-lg" aria-hidden="true">🔥</div>
				<h2 class="text-sm font-extrabold uppercase">Build Your Streak</h2>
				<p class="mt-1 text-xs font-semibold text-[var(--ink-muted)]">
					Earn XP daily by listening, speaking, and encouraging readers in the community guide.
				</p>
			</Card>
		</div>
	</div>
</main>
