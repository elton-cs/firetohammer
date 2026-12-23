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
		<p class="mb-5 text-sm font-semibold text-base-content/75">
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
					class="textarea w-full"></textarea>
			</Field>

			{#if errorMsg}
				<div class="alert alert-soft py-2.5 text-xs font-bold alert-error" role="alert">
					<span>{errorMsg}</span>
				</div>
			{/if}

			<div class="flex gap-3 pt-1">
				<Button variant="subtle" size="md" onclick={onClose} class="flex-1">Cancel</Button>
				<Button type="submit" variant="primary" size="md" disabled={busy} class="flex-1">
					{busy ? 'Submitting...' : 'Submit Report'}
				</Button>
			</div>
		</form>
	{/if}
</Modal>
