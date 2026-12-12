<script lang="ts">
	import {
		clearRecordingVote,
		dislikeRecording,
		likeRecording,
		type VoteKind,
		type VoteResponse
	} from '#lib/api/index.ts';
	import { authState } from '#lib/state/auth.svelte.ts';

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

<div class="flex flex-wrap items-center gap-2">
	<button
		type="button"
		disabled={busy}
		onclick={() => handleVote('like')}
		class="btn px-2.5 py-1 text-xs {userVote === 'like' ? 'btn-primary' : 'btn-subtle'}"
	>
		<span>Like</span>
		<span class="font-mono-meta">{likes}</span>
	</button>

	<button
		type="button"
		disabled={busy}
		onclick={() => handleVote('dislike')}
		class="btn px-2.5 py-1 text-xs {userVote === 'dislike' ? 'btn-primary' : 'btn-subtle'}"
	>
		<span>Dislike</span>
		<span class="font-mono-meta">{dislikes}</span>
	</button>

	{#if userVote !== null}
		<button
			type="button"
			disabled={busy}
			onclick={() => handleVote(userVote)}
			class="btn btn-subtle px-2 py-1 text-xs"
		>
			Clear
		</button>
	{/if}

	{#if onReport}
		<button
			type="button"
			onclick={handleReportClick}
			class="btn btn-subtle ml-auto px-2.5 py-1 text-xs"
		>
			Report
		</button>
	{/if}
</div>

{#if errorMsg}
	<p class="mt-1 text-xs text-[var(--ink-secondary)]">{errorMsg}</p>
{/if}
