<script lang="ts">
	import { Flag, ThumbsDown, ThumbsUp } from '@lucide/svelte';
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

<div class="flex flex-col items-end gap-1">
	<div class="flex {isVertical ? 'flex-col items-end gap-1.5' : 'items-center gap-2.5'}">
		<div class="flex items-center gap-1.5">
			<span class="text-xs leading-none font-bold text-base-content/60 tabular-nums">
				{likes}
			</span>
			<Button
				circle
				size="sm"
				active={userVote === 'like'}
				disabled={busy}
				onclick={() => handleVote('like')}
				ariaLabel="Like — this recording matches the verse"
				ariaPressed={userVote === 'like'}
				title="Like"
			>
				<ThumbsUp
					class="h-4 w-4"
					fill={userVote === 'like' ? 'currentColor' : 'none'}
					strokeWidth={2}
					aria-hidden="true"
				/>
			</Button>
		</div>

		<div class="flex items-center gap-1.5">
			<span class="text-xs leading-none font-bold text-base-content/60 tabular-nums">
				{dislikes}
			</span>
			<Button
				circle
				size="sm"
				active={userVote === 'dislike'}
				disabled={busy}
				onclick={() => handleVote('dislike')}
				ariaLabel="Dislike — this recording does not match the verse"
				ariaPressed={userVote === 'dislike'}
				title="Dislike"
			>
				<ThumbsDown
					class="h-4 w-4"
					fill={userVote === 'dislike' ? 'currentColor' : 'none'}
					strokeWidth={2}
					aria-hidden="true"
				/>
			</Button>
		</div>

		{#if onReport}
			<div class="flex items-center gap-1.5">
				<Button
					circle
					size="sm"
					variant="outline"
					onclick={handleReportClick}
					ariaLabel="Report recording"
					title="Report"
				>
					<Flag class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
				</Button>
			</div>
		{/if}
	</div>

	{#if errorMsg}
		<p class="text-right text-[11px] font-bold text-error" role="alert">{errorMsg}</p>
	{/if}
</div>
