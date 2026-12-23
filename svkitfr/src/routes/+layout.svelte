<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { Flame, Moon, Sun } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import favicon from '#lib/assets/favicon.svg';
	import AuthModal from '#lib/components/AuthModal.svelte';
	import StyleSwitcher from '#lib/components/StyleSwitcher.svelte';
	import XpToast from '#lib/components/XpToast.svelte';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { gamificationState } from '#lib/state/gamification.svelte.ts';
	import { statsState } from '#lib/state/stats.svelte.ts';
	import { styleState } from '#lib/state/style.svelte.ts';
	import { themeState } from '#lib/state/theme.svelte.ts';
	import { Button, SegmentedNav, type SegmentedItem } from '#lib/ui/index.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	onMount(() => {
		themeState.init();
		styleState.init();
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
	const isViewportLocked = $derived(
		page.url.pathname === '/live' || page.url.pathname === '/record'
	);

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
	<div class="fixed top-4 right-4 z-40 flex items-center gap-2 sm:top-5 sm:right-6">
		<StyleSwitcher showLabelOnMobile globalShortcuts />
		<Button
			variant="subtle"
			size="sm"
			onclick={() => themeState.toggle()}
			ariaLabel={themeState.dark ? 'Switch to light theme' : 'Switch to dark theme'}
			class="h-10 !min-h-0 w-10 rounded-[var(--radius-ui)] !p-0"
		>
			{#if themeState.dark}
				<Moon class="h-[18px] w-[18px]" strokeWidth={2.25} aria-hidden="true" />
			{:else}
				<Sun class="h-[18px] w-[18px]" strokeWidth={2.25} aria-hidden="true" />
			{/if}
		</Button>
	</div>
	{@render children()}
{:else}
	<div
		class="ui-app-shell flex flex-col bg-[var(--bg)] text-[var(--ink)] {isViewportLocked
			? 'h-dvh overflow-hidden'
			: 'min-h-dvh'}"
	>
		<header
			class="ui-header sticky top-0 z-40 shrink-0 border-b border-[var(--border)] bg-[var(--bg)]"
		>
			<div
				class="mx-auto grid max-w-5xl grid-cols-[1fr_auto] items-center gap-x-3 gap-y-2.5 px-4 py-2.5 sm:px-6 sm:py-3 md:grid-cols-[1fr_auto_1fr]"
			>
				<div class="flex items-center gap-2.5 justify-self-start">
					<a
						href={resolve('/')}
						class="group flex items-center gap-2.5 text-base font-extrabold tracking-wide uppercase"
					>
						<span
							class="ui-logo-mark flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--fire)] text-white transition-transform group-hover:scale-105"
							aria-hidden="true"
						>
							<Flame class="h-5 w-5" fill="currentColor" strokeWidth={2} />
						</span>
						<span class="hidden sm:inline">Fire to Hammer</span>
					</a>
				</div>

				<div class="flex items-center gap-2 justify-self-end md:order-3">
					<StyleSwitcher globalShortcuts />

					<Button
						variant="subtle"
						size="sm"
						onclick={() => themeState.toggle()}
						ariaLabel={themeState.dark ? 'Switch to light theme' : 'Switch to dark theme'}
						class="h-10 !min-h-0 w-10 rounded-[var(--radius-ui)] !p-0"
					>
						{#if themeState.dark}
							<Moon class="h-[18px] w-[18px]" strokeWidth={2.25} aria-hidden="true" />
						{:else}
							<Sun class="h-[18px] w-[18px]" strokeWidth={2.25} aria-hidden="true" />
						{/if}
					</Button>

					{#if authState.loading}
						<span class="ui-label px-2">...</span>
					{:else if authState.user}
						<Button
							variant="outline"
							size="sm"
							active={isActive('/profile')}
							href={resolve('/profile')}
							class="h-10 !min-h-0 max-w-[140px] rounded-[var(--radius-ui)] px-3.5 text-xs sm:max-w-none sm:text-sm"
						>
							<span class="truncate">@{authState.user.username}</span>
						</Button>
					{:else}
						<Button
							variant="fire"
							size="sm"
							onclick={() => authState.openModal('login')}
							class="h-10 !min-h-0 rounded-[var(--radius-ui)] px-4 text-xs sm:text-sm"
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

		<main
			class="mx-auto flex w-full max-w-5xl flex-1 flex-col px-4 sm:px-6 {isViewportLocked
				? 'min-h-0 overflow-hidden pt-5 pb-0 sm:pt-8 sm:pb-0'
				: 'py-5 sm:py-8'}"
		>
			{@render children()}
		</main>
	</div>
{/if}

<XpToast />
<AuthModal />
