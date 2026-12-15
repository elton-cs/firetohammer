<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import favicon from '#lib/assets/favicon.svg';
	import AuthModal from '#lib/components/AuthModal.svelte';
	import XpToast from '#lib/components/XpToast.svelte';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { themeState } from '#lib/state/theme.svelte.ts';
	import { Button, SegmentedNav, type SegmentedItem } from '#lib/ui/index.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	onMount(() => {
		themeState.init();
		gamificationState.init();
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

	const isLanding = $derived(page.url.pathname === '/');

	const navItems = $derived.by((): SegmentedItem[] => {
		const items: SegmentedItem[] = [
			{ id: '/live', label: 'LISTEN', href: resolve('/live') },
			{ id: '/record', label: 'SPEAK', href: resolve('/record') },
			{ id: '/feed', label: 'GUIDE', href: resolve('/feed') },
			{ id: '/read', label: 'READ', href: resolve('/read') }
		];
		if (authState.user?.role === 'admin') {
			items.push({ id: '/admin', label: 'ADMIN', href: resolve('/admin') });
		}
		return items;
	});

	const activeNavId = $derived.by(() => {
		const match = navItems.find((item) => isActive(item.id));
		return match ? match.id : '';
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
	<title>Fire to Hammer — Shared Bible Audio</title>
</svelte:head>

{#if isLanding}
	{@render children()}
{:else}
	<div class="flex min-h-screen flex-col bg-[var(--bg)] text-[var(--ink)]">
		<header class="sticky top-0 z-40 border-b-2 border-[var(--border)] bg-[var(--bg)]">
			<div
				class="mx-auto grid max-w-5xl grid-cols-[1fr_auto] items-center gap-x-3 gap-y-3 px-4 py-3 sm:px-6 md:grid-cols-[1fr_auto_1fr]"
			>
				<div class="flex items-center gap-2.5 justify-self-start">
					<a
						href={resolve('/')}
						class="group flex items-center gap-2.5 text-base font-extrabold tracking-wide uppercase"
					>
						<span
							class="flex h-9 w-9 items-center justify-center rounded-xl border-2 border-[var(--fire-lip)] bg-[var(--fire)] text-white shadow-sm transition-transform group-hover:scale-105"
							aria-hidden="true"
						>
							<svg class="h-5 w-5" viewBox="0 0 24 24" fill="currentColor">
								<path
									d="M12 2c.7 3.2 3.2 5.3 4.8 7.5 1.3 1.8 2.2 3.6 2.2 5.5a7 7 0 1 1-14 0c0-2.1.9-3.9 2.1-5.5.4 1.5 1.4 2.4 2.6 2.4 0-3.4 1.3-6.6 2.3-9.9Z"
								/>
							</svg>
						</span>
						<span class="hidden sm:inline">Fire to Hammer</span>
					</a>
				</div>

				<div class="flex items-center gap-2 justify-self-end md:order-3">
					<a
						href={resolve('/profile')}
						title="Daily Goal: {gamificationState.dailyXp}/{gamificationState.dailyGoal} XP • {gamificationState.streak} day streak"
						class="hidden items-center gap-1.5 rounded-xl border-2 border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs font-extrabold transition-colors hover:border-[var(--fire)] sm:inline-flex"
					>
						<span class="text-[var(--fire)]" aria-hidden="true">🔥</span>
						<span class="tabular-nums">{gamificationState.streak}</span>
						<span class="text-[var(--ink-muted)]">•</span>
						<span class="text-[var(--gold-lip)] tabular-nums dark:text-[var(--gold)]">
							{gamificationState.dailyXp} XP
						</span>
					</a>

					{#if statsState.stats}
						<a
							href={resolve('/live')}
							title="{statsState.stats.online_users} listening live right now"
							class="hidden items-center gap-1.5 rounded-xl border-2 border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-xs font-extrabold transition-colors hover:border-[var(--sky)] lg:inline-flex"
						>
							<span class="h-2 w-2 animate-pulse rounded-full bg-[var(--brand)]"></span>
							<span class="tabular-nums">{statsState.stats.online_users}</span>
						</a>
					{/if}

					<Button
						variant="subtle"
						size="md"
						onclick={() => themeState.toggle()}
						ariaLabel={themeState.dark ? 'Switch to light theme' : 'Switch to dark theme'}
						class="h-[38px] w-[38px] rounded-xl !p-0 sm:h-[42px] sm:w-[42px]"
					>
						{#if themeState.dark}
							<svg
								class="h-4 w-4 sm:h-[18px] sm:w-[18px]"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2.25"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
							</svg>
						{:else}
							<svg
								class="h-4 w-4 sm:h-[18px] sm:w-[18px]"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2.25"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<circle cx="12" cy="12" r="4" />
								<path d="M12 2v2" />
								<path d="M12 20v2" />
								<path d="m4.93 4.93 1.41 1.41" />
								<path d="m17.66 17.66 1.41 1.41" />
								<path d="M2 12h2" />
								<path d="M20 12h2" />
								<path d="m6.34 17.66-1.41 1.41" />
								<path d="m19.07 4.93-1.41 1.41" />
							</svg>
						{/if}
					</Button>

					{#if authState.loading}
						<span class="ui-label px-2">...</span>
					{:else if authState.user}
						<Button
							variant="outline"
							size="md"
							active={isActive('/profile')}
							href={resolve('/profile')}
							class="h-[38px] rounded-xl !px-3.5 !py-0 text-xs sm:h-[42px] sm:text-sm"
						>
							@{authState.user.username}
						</Button>
					{:else}
						<Button
							variant="sky"
							size="md"
							onclick={() => authState.openModal('login')}
							class="h-[38px] rounded-xl !px-4 !py-0 text-xs sm:h-[42px] sm:text-sm"
						>
							Login
						</Button>
					{/if}
				</div>

				<SegmentedNav
					items={navItems}
					activeId={activeNavId}
					ariaLabel="Primary"
					class="col-span-2 w-full md:order-2 md:col-span-1 md:w-auto"
				/>
			</div>
		</header>

		<main class="mx-auto flex w-full max-w-5xl flex-1 flex-col px-4 py-6 sm:px-6 sm:py-8">
			{@render children()}
		</main>
	</div>
{/if}

<XpToast />
<AuthModal />
