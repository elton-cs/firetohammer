<script lang="ts">
	import { reportRecording } from '#lib/api/index.ts';

	interface Props {
		recordingId: string | null;
		onClose: () => void;
		onReported?: (recordingId: string) => void;
	}

	let { recordingId, onClose, onReported }: Props = $props();

	let reason = $state('');
	let busy = $state(false);
	let errorMsg = $state<string | null>(null);
	let done = $state(false);

	$effect(() => {
		if (recordingId) {
			reason = '';
			errorMsg = null;
			done = false;
		}
	});

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!recordingId || busy) return;
		busy = true;
		errorMsg = null;
		try {
			await reportRecording(recordingId, reason.trim() || undefined);
			done = true;
			onReported?.(recordingId);
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Failed to submit report';
		} finally {
			busy = false;
		}
	}
</script>

{#if recordingId}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
		role="dialog"
		aria-modal="true"
		aria-label="Report recording"
	>
		<div class="card-bw w-full max-w-md p-6">
			<div class="mb-4 flex items-center justify-between border-b border-[var(--border)] pb-3">
				<h2 class="text-sm font-semibold tracking-wide uppercase">Report Recording</h2>
				<button type="button" onclick={onClose} class="btn btn-subtle px-2 py-1 text-xs">
					Close
				</button>
			</div>

			{#if done}
				<p class="mb-4 text-sm text-[var(--ink-secondary)]">
					Report submitted. Thank you for helping keep recordings accurate.
				</p>
				<button type="button" onclick={onClose} class="btn btn-primary w-full">Done</button>
			{:else}
				<form onsubmit={submit} class="space-y-4">
					<div>
						<label
							for="report-reason"
							class="mb-1.5 block text-xs font-medium text-[var(--ink-secondary)]"
						>
							Reason (optional, max 1000 chars)
						</label>
						<textarea
							id="report-reason"
							bind:value={reason}
							maxlength={1000}
							rows={3}
							placeholder="Misread verse, background noise, empty audio..."
							class="input-bw"></textarea>
					</div>

					{#if errorMsg}
						<p class="text-xs text-[var(--ink)]">{errorMsg}</p>
					{/if}

					<div class="flex justify-end gap-2">
						<button type="button" onclick={onClose} class="btn btn-subtle">Cancel</button>
						<button type="submit" disabled={busy} class="btn btn-primary">
							{busy ? 'Submitting...' : 'Submit Report'}
						</button>
					</div>
				</form>
			{/if}
		</div>
	</div>
{/if}
