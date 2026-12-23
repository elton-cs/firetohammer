<script lang="ts">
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
		onVoteChange?: (res: VoteResponse) => void;
		onReport?: () => void;
	}

	let { recordingId, likes, dislikes, userVote = null, onVoteChange, onReport }: Props = $props();

	let busy = $state(false);
	let errorMsg = $state<string | null>(null);

	const thumbUpPath =
		'M7 10v12M15 5.88 14 10h5.83a2 2 0 0 1 1.92 2.56l-2.33 8A2 2 0 0 1 17.5 22H4a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h2.76a2 2 0 0 0 1.79-1.11L12 2a3.13 3.13 0 0 1 3 3.88Z';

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
</script>

<div class="flex flex-col items-end gap-1">
	<div class="flex items-start gap-2">
		<div class="flex flex-col items-center gap-1">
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
				<svg
					class="h-4 w-4"
					viewBox="0 0 24 24"
					fill={userVote === 'like' ? 'currentColor' : 'none'}
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d={thumbUpPath} />
				</svg>
			</Button>
			<span class="text-[11px] leading-none font-bold text-[var(--ink-muted)] tabular-nums">
				{likes}
			</span>
		</div>

		<div class="flex flex-col items-center gap-1">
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
				<svg
					class="h-4 w-4"
					viewBox="0 0 24 24"
					fill={userVote === 'dislike' ? 'currentColor' : 'none'}
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<g transform="translate(0 24) scale(1 -1)"><path d={thumbUpPath} /></g>
				</svg>
			</Button>
			<span class="text-[11px] leading-none font-bold text-[var(--ink-muted)] tabular-nums">
				{dislikes}
			</span>
		</div>

		{#if onReport}
			<div class="flex flex-col items-center gap-1">
				<Button
					circle
					size="sm"
					variant="outline"
					onclick={handleReportClick}
					ariaLabel="Report recording"
					title="Report"
				>
					<svg
						class="h-4 w-4"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" />
						<path d="M4 22v-7" />
					</svg>
				</Button>
				<span class="text-[11px] leading-none font-bold text-[var(--ink-muted)]">Report</span>
			</div>
		{/if}
	</div>

	{#if errorMsg}
		<p class="text-xs font-bold text-[var(--accent-rec)]" role="alert">{errorMsg}</p>
	{/if}
</div>
