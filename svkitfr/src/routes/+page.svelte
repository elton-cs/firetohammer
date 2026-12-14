<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button } from '#lib/ui/index.ts';
</script>

<svelte:head>
	<title>FIRE TO HAMMER</title>
</svelte:head>

<main
	class="flex h-dvh flex-col items-center justify-center bg-[var(--bg)] px-6 text-center text-[var(--ink)]"
>
	<h1 class="text-5xl font-bold tracking-wide uppercase md:text-6xl">Fire to Hammer</h1>

	<blockquote class="mt-8 max-w-2xl">
		<p class="text-xl leading-relaxed text-[var(--ink-muted)]">
			&ldquo;Does not my word burn like fire?&rdquo; says the LORD. &ldquo;Is it not like a mighty
			hammer that smashes a rock to pieces?&rdquo;
		</p>
		<footer class="mt-4 text-lg text-[var(--ink-muted)] uppercase">Jeremiah 23:29</footer>
	</blockquote>

	<div class="mt-10">
		<Button variant="primary" size="lg" href={resolve('/live')}>LISTEN</Button>
	</div>
</main>
