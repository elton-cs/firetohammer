<script lang="ts">
	import { ThumbsDown, ThumbsUp } from '@lucide/svelte';
	import {
		clearRecordingVote,
		dislikeRecording,
		likeRecording,
		type VoteKind,
		type VoteResponse
	} from '#lib/api/index.ts';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { Button } from '#lib/ui/index.ts';

	interface Props {
		recordingId: string;
		likes: number;
		dislikes: number;
		userVote?: VoteKind | null;
		orientation?: 'horizontal' | 'vertical';
		onVoteChange?: (res: VoteResponse) => void;
		onReport?: () => void;
	}

	let {
		recordingId,
		likes,
		dislikes,
		userVote = null,
		orientation = 'horizontal',
		onVoteChange,
		onReport
	}: Props = $props();

	let busy = $state(false);
	let errorMsg = $state<string | null>(null);

	async function handleVote(kind: VoteKind) {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		if (busy) return;
		busy = true;
		errorMsg = null;
		try {
			const res =
				userVote === kind
					? await clearRecordingVote(recordingId)
					: kind === 'like'
						? await likeRecording(recordingId)
						: await dislikeRecording(recordingId);
			onVoteChange?.(res);
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Vote failed';
		} finally {
			busy = false;
		}
	}

	function handleReportClick() {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		onReport?.();
	}

	const isVertical = $derived(orientation === 'vertical');
</script>

<div class="flex flex-col items-end {isVertical ? 'h-full justify-between gap-2' : 'gap-1'}">
	<div class="flex flex-col items-end gap-1">
		<div
			class="flex {isVertical ? 'min-w-16 flex-col items-stretch gap-1.5' : 'items-center gap-2'}"
		>
			<Button
				variant="outline"
				size="sm"
				active={userVote === 'like'}
				disabled={busy}
				onclick={() => handleVote('like')}
				ariaLabel="Like — this recording matches the verse"
				ariaPressed={userVote === 'like'}
				title="Like"
				class="gap-1.5 px-2.5 shadow-xs {isVertical ? 'w-full justify-between' : ''}"
			>
				<ThumbsUp
					class="h-3.5 w-3.5 shrink-0"
					fill={userVote === 'like' ? 'currentColor' : 'none'}
					strokeWidth={2.25}
					aria-hidden="true"
				/>
				<span class="text-xs font-extrabold tabular-nums">{likes}</span>
			</Button>

			<Button
				variant="outline"
				size="sm"
				active={userVote === 'dislike'}
				disabled={busy}
				onclick={() => handleVote('dislike')}
				ariaLabel="Dislike — this recording does not match the verse"
				ariaPressed={userVote === 'dislike'}
				title="Dislike"
				class="gap-1.5 px-2.5 shadow-xs {isVertical ? 'w-full justify-between' : ''}"
			>
				<ThumbsDown
					class="h-3.5 w-3.5 shrink-0"
					fill={userVote === 'dislike' ? 'currentColor' : 'none'}
					strokeWidth={2.25}
					aria-hidden="true"
				/>
				<span class="text-xs font-extrabold tabular-nums">{dislikes}</span>
			</Button>
		</div>

		{#if errorMsg}
			<p class="text-right text-[11px] font-bold text-error" role="alert">{errorMsg}</p>
		{/if}
	</div>

	{#if onReport}
		<button
			type="button"
			onclick={handleReportClick}
			class="link text-[11px] leading-none font-semibold whitespace-nowrap text-base-content/55 transition-colors hover:text-error"
		>
			Report abuse?
		</button>
	{/if}
</div>
