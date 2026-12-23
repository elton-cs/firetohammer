<script lang="ts">
	import { fly } from 'svelte/transition';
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

<div bind:this={containerEl} class="relative inline-flex items-center">
	<div
		class="ui-btn ui-btn-subtle inline-flex h-10 items-center overflow-hidden rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--surface)] text-[var(--ink)]"
	>
		<button
			type="button"
			onclick={toggleMenu}
			aria-expanded={open}
			aria-haspopup="menu"
			aria-label={`Choose UI style (current: ${styleState.currentMeta.name})`}
			title={`Style: ${styleState.currentMeta.name} — click to pick`}
			class="flex h-full cursor-pointer items-center gap-2 px-2.5 text-xs font-extrabold tracking-wide transition-colors hover:bg-[var(--surface-hover)] sm:px-3"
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
			<svg
				class="h-3.5 w-3.5 text-[var(--ink-muted)] transition-transform duration-150 {open
					? 'rotate-180'
					: ''}"
				viewBox="0 0 16 16"
				fill="none"
				stroke="currentColor"
				stroke-width="2.25"
				stroke-linecap="round"
				stroke-linejoin="round"
				aria-hidden="true"
			>
				<path d="m4 6 4 4 4-4" />
			</svg>
		</button>

		<button
			type="button"
			onclick={cycleNext}
			aria-label="Cycle to next UI style"
			title="Cycle next style (Alt+])"
			class="flex h-full w-8 cursor-pointer items-center justify-center border-l border-[var(--track)] text-[var(--ink-secondary)] transition-colors hover:bg-[var(--surface-hover)] hover:text-[var(--ink)]"
		>
			<svg
				class="h-3.5 w-3.5"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="2.5"
				stroke-linecap="round"
				stroke-linejoin="round"
				aria-hidden="true"
			>
				<path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
				<path d="M3 3v5h5" />
				<path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
				<path d="M16 16h5v5" />
			</svg>
		</button>
	</div>

	{#if open}
		<div
			transition:fly={{ y: -6, duration: 150 }}
			role="menu"
			aria-label="UI Styles"
			class="ui-card-modal absolute top-[calc(100%+0.5rem)] right-0 z-50 w-72 border border-[var(--border)] bg-[var(--bg)] p-2.5 text-left shadow-xl ring-1 ring-[var(--track)] sm:w-80"
		>
			<div
				class="mb-2 flex items-center justify-between gap-2 border-b border-[var(--border)] px-1.5 pb-2"
			>
				<div>
					<p class="ui-label text-[var(--ink)]">Style Preview</p>
					<p class="text-[11px] font-semibold text-[var(--ink-muted)]">
						{currentIndex}/{APP_STYLES.length} · Alt+[ / Alt+]
					</p>
				</div>
				<div class="flex items-center gap-1">
					<button
						type="button"
						onclick={cyclePrev}
						aria-label="Previous style"
						title="Previous style (Alt+[)"
						class="ui-btn ui-btn-subtle flex h-7 w-7 cursor-pointer items-center justify-center rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--surface)] text-[var(--ink)] hover:bg-[var(--surface-hover)]"
					>
						<svg
							class="h-3.5 w-3.5"
							viewBox="0 0 16 16"
							fill="none"
							stroke="currentColor"
							stroke-width="2.5"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path d="m10 4-4 4 4 4" />
						</svg>
					</button>
					<button
						type="button"
						onclick={cycleNext}
						aria-label="Next style"
						title="Next style (Alt+])"
						class="ui-btn ui-btn-subtle flex h-7 w-7 cursor-pointer items-center justify-center rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--surface)] text-[var(--ink)] hover:bg-[var(--surface-hover)]"
					>
						<svg
							class="h-3.5 w-3.5"
							viewBox="0 0 16 16"
							fill="none"
							stroke="currentColor"
							stroke-width="2.5"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path d="m6 4 4 4-4 4" />
						</svg>
					</button>
				</div>
			</div>

			<div class="space-y-1">
				{#each APP_STYLES as style (style.id)}
					{@const active = styleState.current === style.id}
					<button
						type="button"
						role="menuitemradio"
						aria-checked={active}
						onclick={() => selectStyle(style.id)}
						class="flex w-full cursor-pointer items-center gap-3 rounded-[var(--radius-ui)] border px-2.5 py-2 text-left transition-colors {active
							? 'border-[var(--fire)] bg-[var(--fire-soft)] text-[var(--ink)]'
							: 'border-transparent hover:bg-[var(--surface-hover)]'}"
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
						<span class="min-w-0 flex-1">
							<span class="block text-xs font-extrabold text-[var(--ink)]">
								{style.name}
							</span>
							<span class="block truncate text-[11px] font-semibold text-[var(--ink-muted)]">
								{style.tagline}
							</span>
						</span>
						{#if active}
							<svg
								class="h-4 w-4 shrink-0 text-[var(--fire)]"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="3"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<path d="M20 6 9 17l-5-5" />
							</svg>
						{/if}
					</button>
				{/each}
			</div>

			<div
				class="mt-2 flex items-center justify-between border-t border-[var(--border)] px-1.5 pt-2"
			>
				<span class="text-[11px] font-bold text-[var(--ink-muted)]">
					Mode: {themeState.dark ? 'Dark' : 'Light'}
				</span>
				<button
					type="button"
					onclick={() => themeState.toggle()}
					class="cursor-pointer rounded-[var(--radius-ui)] px-2 py-1 text-[11px] font-extrabold text-[var(--fire)] uppercase transition-colors hover:bg-[var(--surface-hover)]"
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
		class="pointer-events-none fixed top-16 left-1/2 z-50 -translate-x-1/2"
		aria-live="polite"
	>
		<div
			class="ui-toast flex items-center gap-2.5 rounded-[var(--radius-ui)] border border-[var(--border)] bg-[var(--inv-bg)] px-3.5 py-2 text-xs font-extrabold tracking-wide text-[var(--inv-ink)] uppercase shadow-lg"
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
