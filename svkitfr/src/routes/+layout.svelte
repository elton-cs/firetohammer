<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import favicon from '#lib/assets/favicon.svg';
	import AuthModal from '#lib/components/AuthModal.svelte';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { themeState } from '#lib/state/theme.svelte.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	onMount(() => {
		themeState.init();
		void authState.init();
		statsState.startPolling();
		return () => {
			statsState.stopPolling();
		};
	});

	function isActive(href: string): boolean {
		const pathname = page.url.pathname;
		if (href === '/') return pathname === '/';
		return pathname === href || pathname.startsWith(`${href}/`);
	}
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
	<title>NLT Voice — Minimal Bible Audio</title>
</svelte:head>

<div class="flex min-h-screen flex-col bg-[var(--bg)] text-[var(--ink)]">
	<header class="sticky top-0 z-40 border-b border-[var(--border)] bg-[var(--bg)]">
		<div class="mx-auto flex h-14 max-w-5xl items-center justify-between gap-4 px-4 sm:px-6">
			<div class="flex items-center gap-4">
				<a href={resolve('/')} class="text-sm font-semibold tracking-tight uppercase">
					NLT Voice
				</a>
				{#if statsState.stats}
					<span
						class="font-mono-meta hidden items-center gap-1.5 text-xs text-[var(--ink-muted)] sm:inline-flex"
					>
						<span class="inline-block h-1.5 w-1.5 rounded-full bg-[var(--ink)]"></span>
						{statsState.stats.online_users} online
					</span>
				{/if}
			</div>

			<nav class="flex items-center gap-1 sm:gap-2" aria-label="Primary">
				{#each [{ href: resolve('/'), path: '/', label: 'Live' }, { href: resolve('/bible'), path: '/bible', label: 'Bible' }, { href: resolve('/feed'), path: '/feed', label: 'Feed' }, { href: resolve('/record'), path: '/record', label: 'Record' }] as item (item.path)}
					<a
						href={item.href}
						class="px-2.5 py-1.5 text-xs font-medium transition-colors {isActive(item.path)
							? 'bg-[var(--inv-bg)] text-[var(--inv-ink)]'
							: 'text-[var(--ink-secondary)] hover:text-[var(--ink)]'}"
					>
						{item.label}
					</a>
				{/each}
				{#if authState.user?.role === 'admin'}
					<a
						href={resolve('/admin')}
						class="px-2.5 py-1.5 text-xs font-medium transition-colors {isActive('/admin')
							? 'bg-[var(--inv-bg)] text-[var(--inv-ink)]'
							: 'text-[var(--ink-secondary)] hover:text-[var(--ink)]'}"
					>
						Admin
					</a>
				{/if}
			</nav>

			<div class="flex items-center gap-2">
				<button
					type="button"
					onclick={() => themeState.toggle()}
					class="btn btn-subtle px-2 py-1 text-xs"
					aria-label="Toggle monochrome theme"
				>
					{themeState.dark ? 'Light' : 'Dark'}
				</button>

				{#if authState.loading}
					<span class="font-mono-meta text-xs text-[var(--ink-muted)]">...</span>
				{:else if authState.user}
					<a
						href={resolve('/profile')}
						class="btn px-2.5 py-1 text-xs {isActive('/profile') ? 'btn-primary' : 'btn-subtle'}"
					>
						@{authState.user.username}
					</a>
				{:else}
					<button
						type="button"
						onclick={() => authState.openModal('login')}
						class="btn btn-primary px-3 py-1 text-xs"
					>
						Sign In
					</button>
				{/if}
			</div>
		</div>
	</header>

	<main class="mx-auto w-full max-w-5xl flex-1 px-4 py-8 sm:px-6">
		{@render children()}
	</main>
</div>

<AuthModal />
