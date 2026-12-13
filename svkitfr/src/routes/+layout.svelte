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
	import { Button, SegmentedNav, type SegmentedItem } from '#lib/ui/index.ts';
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

	const isLanding = $derived(page.url.pathname === '/');

	const navItems = $derived.by((): SegmentedItem[] => {
		const items: SegmentedItem[] = [
			{ id: '/live', label: 'LISTEN', href: resolve('/live') },
			{ id: '/bible', label: 'BIBLE', href: resolve('/bible') },
			{ id: '/feed', label: 'GUIDE', href: resolve('/feed') },
			{ id: '/record', label: 'SPEAK', href: resolve('/record') }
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
	<title>Hammer to Fire — Minimal Bible Audio</title>
</svelte:head>

{#if isLanding}
	{@render children()}
{:else}
	<div class="flex min-h-screen flex-col bg-[var(--bg)] text-[var(--ink)]">
		<header class="sticky top-0 z-40 border-b border-[var(--border)] bg-[var(--bg)]">
			<div
				class="mx-auto grid max-w-5xl grid-cols-[1fr_auto] items-center gap-x-4 gap-y-3 px-4 py-4 sm:px-6 md:grid-cols-[1fr_auto_1fr]"
			>
				<div class="flex items-center gap-3 justify-self-start">
					<a href={resolve('/')} class="text-base font-bold tracking-wide uppercase">
						Hammer to Fire
					</a>
				</div>

				<div class="flex items-center gap-2 justify-self-end md:order-3">
					<Button
						variant="subtle"
						size="xs"
						onclick={() => themeState.toggle()}
						ariaLabel="Toggle monochrome theme"
					>
						{themeState.dark ? 'Light' : 'Dark'}
					</Button>

					{#if authState.loading}
						<span class="ui-label px-2">...</span>
					{:else if authState.user}
						<Button
							variant="outline"
							size="xs"
							active={isActive('/profile')}
							href={resolve('/profile')}
						>
							@{authState.user.username}
						</Button>
					{:else}
						<Button variant="primary" size="xs" onclick={() => authState.openModal('login')}>
							Sign In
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

		<main class="mx-auto flex w-full max-w-5xl flex-1 flex-col px-4 py-8 sm:px-6">
			{@render children()}
		</main>
	</div>
{/if}

<AuthModal />
