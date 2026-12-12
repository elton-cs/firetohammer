<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { uploadRecording, type CreateRecordingResponse } from '#lib/api/index.ts';
	import { authState } from '#lib/state/auth.svelte.ts';
	import { formatDurationMs } from '#lib/utils/format.ts';

	interface Props {
		book: string;
		chapter: number;
		verse: number;
		onSubmitted?: (res: CreateRecordingResponse) => void;
	}

	const MAX_DURATION_MS = 60_000;
	const MAX_BYTES = 5 * 1024 * 1024;

	let { book, chapter, verse, onSubmitted }: Props = $props();

	let recording = $state(false);
	let elapsedMs = $state(0);
	let audioBlob = $state<Blob | null>(null);
	let previewUrl = $state<string | null>(null);
	let uploading = $state(false);
	let errorMsg = $state<string | null>(null);
	let successMsg = $state<string | null>(null);

	let mediaRecorder: MediaRecorder | null = null;
	let mediaStream: MediaStream | null = null;
	let timer: ReturnType<typeof setInterval> | null = null;
	let chunks: BlobPart[] = [];

	function cleanupMedia() {
		if (timer) {
			clearInterval(timer);
			timer = null;
		}
		if (mediaStream) {
			for (const track of mediaStream.getTracks()) {
				track.stop();
			}
			mediaStream = null;
		}
		mediaRecorder = null;
	}

	function revokePreview() {
		if (previewUrl) {
			URL.revokeObjectURL(previewUrl);
			previewUrl = null;
		}
	}

	onDestroy(() => {
		cleanupMedia();
		revokePreview();
	});

	let lastVerseKey = '';

	$effect(() => {
		const key = `${book}:${chapter}:${verse}`;
		if (key === lastVerseKey) return;
		lastVerseKey = key;
		untrack(() => {
			if (!recording) {
				audioBlob = null;
				revokePreview();
				elapsedMs = 0;
				errorMsg = null;
				successMsg = null;
			}
		});
	});

	async function startRecording() {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		errorMsg = null;
		successMsg = null;
		audioBlob = null;
		revokePreview();

		if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
			errorMsg = 'Audio recording is not supported in this browser.';
			return;
		}

		try {
			mediaStream = await navigator.mediaDevices.getUserMedia({ audio: true });
			const mimeType = MediaRecorder.isTypeSupported('audio/webm;codecs=opus')
				? 'audio/webm;codecs=opus'
				: MediaRecorder.isTypeSupported('audio/webm')
					? 'audio/webm'
					: '';

			if (!mimeType) {
				cleanupMedia();
				errorMsg = 'This browser does not support audio/webm recording.';
				return;
			}

			chunks = [];
			mediaRecorder = new MediaRecorder(mediaStream, { mimeType });
			mediaRecorder.ondataavailable = (e) => {
				if (e.data.size > 0) chunks.push(e.data);
			};
			mediaRecorder.onstop = () => {
				const blob = new Blob(chunks, { type: 'audio/webm' });
				cleanupMedia();
				recording = false;
				if (blob.size > MAX_BYTES) {
					errorMsg = 'Recording exceeds the 5 MB limit. Please record a shorter clip.';
					return;
				}
				audioBlob = blob;
				previewUrl = URL.createObjectURL(blob);
			};

			mediaRecorder.start(250);
			recording = true;
			elapsedMs = 0;
			const startedAt = Date.now();
			timer = setInterval(() => {
				elapsedMs = Date.now() - startedAt;
				if (elapsedMs >= MAX_DURATION_MS) {
					stopRecording();
				}
			}, 100);
		} catch (err) {
			cleanupMedia();
			recording = false;
			errorMsg = err instanceof Error ? err.message : 'Microphone access denied';
		}
	}

	function stopRecording() {
		if (mediaRecorder && mediaRecorder.state !== 'inactive') {
			mediaRecorder.stop();
		}
	}

	async function submit() {
		if (!authState.user) {
			authState.openModal('login');
			return;
		}
		if (!audioBlob || uploading) return;
		uploading = true;
		errorMsg = null;
		successMsg = null;
		try {
			const res = await uploadRecording(book, chapter, verse, audioBlob);
			successMsg = `Submitted (${formatDurationMs(res.duration_ms)}). Status: ${res.status}.`;
			audioBlob = null;
			revokePreview();
			onSubmitted?.(res);
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : 'Upload failed';
		} finally {
			uploading = false;
		}
	}
</script>

<div class="card-bw space-y-4 p-5">
	<div class="flex items-center justify-between border-b border-[var(--border)] pb-3">
		<span class="text-xs font-semibold tracking-wide uppercase">Audio Recorder (WebM)</span>
		<span class="font-mono-meta text-xs text-[var(--ink-secondary)]">
			{formatDurationMs(elapsedMs)} / 01:00 max
		</span>
	</div>

	<div class="h-[2px] w-full bg-[var(--border)]">
		<div
			class="h-full bg-[var(--ink)] transition-[width] duration-100"
			style:width="{Math.min(100, (elapsedMs / MAX_DURATION_MS) * 100)}%"
		></div>
	</div>

	<div class="flex flex-wrap items-center gap-2">
		{#if !recording}
			<button type="button" onclick={startRecording} class="btn btn-primary">
				{audioBlob ? 'Re-record' : 'Start Recording'}
			</button>
		{:else}
			<button type="button" onclick={stopRecording} class="btn btn-primary">
				Stop Recording
			</button>
			<span class="font-mono-meta text-xs text-[var(--ink-secondary)]">Recording...</span>
		{/if}
	</div>

	{#if previewUrl && audioBlob}
		<div class="space-y-3 border-t border-[var(--border)] pt-4">
			<div class="flex items-center justify-between text-xs text-[var(--ink-secondary)]">
				<span>Preview</span>
				<span class="font-mono-meta">{(audioBlob.size / 1024).toFixed(1)} KB</span>
			</div>
			<audio src={previewUrl} controls class="w-full"></audio>
			<button type="button" disabled={uploading} onclick={submit} class="btn btn-primary w-full">
				{uploading ? 'Uploading...' : 'Submit Recording'}
			</button>
		</div>
	{/if}

	{#if errorMsg}
		<p class="border border-[var(--border-strong)] p-3 text-xs">{errorMsg}</p>
	{/if}

	{#if successMsg}
		<p class="border border-[var(--border)] bg-[var(--surface)] p-3 text-xs">{successMsg}</p>
	{/if}
</div>
