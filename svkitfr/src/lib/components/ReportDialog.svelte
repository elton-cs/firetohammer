<script lang="ts">
	import { reportRecording } from '#lib/api/index.ts';
	import { Button, Field, Modal } from '#lib/ui/index.ts';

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

<Modal open={Boolean(recordingId)} {onClose} ariaLabel="Report recording" title="Report Recording">
	{#if done}
		<p class="mb-5 text-sm text-[var(--ink-secondary)]">
			Report submitted. Thank you for helping keep recordings accurate.
		</p>
		<Button variant="primary" onclick={onClose} class="w-full">Done</Button>
	{:else}
		<form onsubmit={submit} class="space-y-4">
			<Field id="report-reason" label="Reason (optional, max 1000 chars)">
				<textarea
					id="report-reason"
					bind:value={reason}
					maxlength={1000}
					rows={3}
					placeholder="Misread verse, background noise, empty audio..."
					class="ui-input"></textarea>
			</Field>

			{#if errorMsg}
				<p class="rounded-xl border border-[var(--border-ink)] px-3 py-2 text-xs">{errorMsg}</p>
			{/if}

			<div class="flex justify-end gap-2">
				<Button variant="subtle" size="sm" onclick={onClose}>Cancel</Button>
				<Button type="submit" variant="primary" size="sm" disabled={busy}>
					{busy ? 'Submitting...' : 'Submit Report'}
				</Button>
			</div>
		</form>
	{/if}
</Modal>
