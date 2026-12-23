<script lang="ts">
	import { fly } from 'svelte/transition';
	import { Check, ChevronDown, ChevronLeft, ChevronRight, RefreshCw } from '@lucide/svelte';
	import { APP_STYLES, styleState, type AppStyle } from '#lib/state/style.svelte.ts';
	import { themeState } from '#lib/state/theme.svelte.ts';

	interface Props {
		showLabelOnMobile?: boolean;
		globalShortcuts?: boolean;
	}

	let { showLabelOnMobile = false, globalShortcuts = false }: Props = $props();

	let open = $state(false);
	let containerEl = $state<HTMLDivElement | null>(null);
	let badgeVisible = $state(false);
	let badgeTimer: ReturnType<typeof setTimeout> | null = null;

	const currentIndex = $derived(APP_STYLES.findIndex((s) => s.id === styleState.current) + 1);

	function flashStyleBadge() {
		if (open) return;
		badgeVisible = true;
		if (badgeTimer) clearTimeout(badgeTimer);
		badgeTimer = setTimeout(() => {
			badgeVisible = false;
			badgeTimer = null;
		}, 1400);
	}

	function cycleNext() {
		styleState.next();
		flashStyleBadge();
	}

	function cyclePrev() {
		styleState.prev();
		flashStyleBadge();
	}

	function toggleMenu() {
		open = !open;
		if (open) {
			badgeVisible = false;
			if (badgeTimer) {
				clearTimeout(badgeTimer);
				badgeTimer = null;
			}
		}
	}

	function selectStyle(id: AppStyle) {
		styleState.set(id);
	}

	function handleWindowKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.preventDefault();
			open = false;
			return;
		}
		if (!globalShortcuts) return;
		const target = e.target as HTMLElement | null;
		if (
			target &&
			(target.tagName === 'INPUT' ||
				target.tagName === 'TEXTAREA' ||
				target.tagName === 'SELECT' ||
				target.isContentEditable)
		) {
			return;
		}
		if (e.altKey && !e.ctrlKey && !e.metaKey && e.key === ']') {
			e.preventDefault();
			cycleNext();
		} else if (e.altKey && !e.ctrlKey && !e.metaKey && e.key === '[') {
			e.preventDefault();
			cyclePrev();
		}
	}

	function handleWindowPointerDown(e: PointerEvent) {
		if (!open || !containerEl) return;
		if (!containerEl.contains(e.target as Node)) {
			open = false;
		}
	}
</script>

<svelte:window onkeydown={handleWindowKeydown} onpointerdown={handleWindowPointerDown} />

<div bind:this={containerEl} class="dropdown dropdown-end {open ? 'dropdown-open' : ''}">
	<div class="join">
		<button
			type="button"
			onclick={toggleMenu}
			aria-expanded={open}
			aria-haspopup="menu"
			aria-label={`Choose UI style (current: ${styleState.currentMeta.name})`}
			title={`Style: ${styleState.currentMeta.name} — click to pick`}
			class="btn join-item h-10 border-base-300 bg-base-100 px-2.5 text-xs font-bold tracking-wide btn-sm sm:px-3"
		>
			<span class="flex items-center -space-x-1" aria-hidden="true">
				{#each styleState.currentMeta.swatches as color, i (i)}
					<span
						class="inline-block h-2.5 w-2.5 border border-black/20"
						style:background-color={color}
						style:border-radius={styleState.currentMeta.radiusPreview}
					></span>
				{/each}
			</span>
			<span class={showLabelOnMobile ? 'inline' : 'hidden lg:inline'}>
				{styleState.currentMeta.shortName}
			</span>
			<ChevronDown
				class="h-3.5 w-3.5 text-base-content/60 transition-transform duration-150 {open
					? 'rotate-180'
					: ''}"
				strokeWidth={2.25}
				aria-hidden="true"
			/>
		</button>

		<button
			type="button"
			onclick={cycleNext}
			aria-label="Cycle to next UI style"
			title="Cycle next style (Alt+])"
			class="btn join-item btn-square h-10 w-8 border-base-300 bg-base-100 text-base-content/75 btn-sm"
		>
			<RefreshCw class="h-3.5 w-3.5" strokeWidth={2.5} aria-hidden="true" />
		</button>
	</div>

	{#if open}
		<div
			transition:fly={{ y: -6, duration: 150 }}
			role="menu"
			aria-label="UI Styles"
			class="dropdown-content card z-50 mt-2 w-56 border-base-300 bg-base-100 p-2 text-left shadow-xl card-border"
		>
			<div
				class="mb-1.5 flex items-center justify-between gap-2 border-b border-base-300 px-1.5 pb-1.5"
			>
				<p class="text-xs font-extrabold tracking-wider text-base-content/70 uppercase">Style</p>
				<div class="join">
					<button
						type="button"
						onclick={cyclePrev}
						aria-label="Previous style"
						title="Previous style (Alt+[)"
						class="btn join-item btn-square btn-xs"
					>
						<ChevronLeft class="h-3.5 w-3.5" strokeWidth={2.5} aria-hidden="true" />
					</button>
					<button
						type="button"
						onclick={cycleNext}
						aria-label="Next style"
						title="Next style (Alt+])"
						class="btn join-item btn-square btn-xs"
					>
						<ChevronRight class="h-3.5 w-3.5" strokeWidth={2.5} aria-hidden="true" />
					</button>
				</div>
			</div>

			<ul class="menu w-full gap-1 menu-sm p-0">
				{#each APP_STYLES as style (style.id)}
					{@const active = styleState.current === style.id}
					<li>
						<button
							type="button"
							role="menuitemradio"
							aria-checked={active}
							onclick={() => selectStyle(style.id)}
							class="flex w-full items-center gap-3 font-bold {active
								? 'bg-secondary/15 text-base-content'
								: ''}"
						>
							<span class="flex shrink-0 items-center gap-1" aria-hidden="true">
								{#each style.swatches as color, i (i)}
									<span
										class="inline-block h-3.5 w-3.5 border border-black/15"
										style:background-color={color}
										style:border-radius={style.radiusPreview}
									></span>
								{/each}
							</span>
							<span class="min-w-0 flex-1 text-xs font-extrabold">
								{style.name}
							</span>
							{#if active}
								<Check class="h-4 w-4 shrink-0 text-secondary" strokeWidth={3} aria-hidden="true" />
							{/if}
						</button>
					</li>
				{/each}
			</ul>

			<div class="mt-1.5 flex items-center justify-between border-t border-base-300 px-1.5 pt-1.5">
				<span class="text-[11px] font-bold text-base-content/60">
					{themeState.dark ? 'Dark' : 'Light'}
				</span>
				<button
					type="button"
					onclick={() => themeState.toggle()}
					class="btn btn-ghost text-[11px] font-extrabold text-secondary uppercase btn-xs"
				>
					Switch to {themeState.dark ? 'Light' : 'Dark'}
				</button>
			</div>
		</div>
	{/if}
</div>

{#if globalShortcuts && badgeVisible}
	<div
		transition:fly={{ y: -12, duration: 180 }}
		class="pointer-events-none toast toast-center toast-top top-16 z-50"
		aria-live="polite"
	>
		<div
			class="alert border-base-300 bg-neutral px-4 py-2 text-xs font-extrabold tracking-wide text-neutral-content uppercase shadow-lg"
		>
			<span class="flex items-center gap-1" aria-hidden="true">
				{#each styleState.currentMeta.swatches as color, i (i)}
					<span
						class="inline-block h-2.5 w-2.5 border border-white/25"
						style:background-color={color}
						style:border-radius={styleState.currentMeta.radiusPreview}
					></span>
				{/each}
			</span>
			<span>{styleState.currentMeta.name}</span>
			<span class="tabular-nums opacity-65">{currentIndex}/{APP_STYLES.length}</span>
		</div>
	</div>
{/if}
