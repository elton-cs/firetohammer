import { getGlobalStats, type GlobalStatsResponse } from '#lib/api/index.ts';

class StatsState {
	stats = $state<GlobalStatsResponse | null>(null);
	private timer: ReturnType<typeof setInterval> | null = null;

	async refresh() {
		try {
			this.stats = await getGlobalStats();
		} catch {
			// Ignore transient stats errors
		}
	}

	startPolling(intervalMs = 15000) {
		if (this.timer) return;
		void this.refresh();
		this.timer = setInterval(() => {
			void this.refresh();
		}, intervalMs);
	}

	stopPolling() {
		if (this.timer) {
			clearInterval(this.timer);
			this.timer = null;
		}
	}
}

export const statsState = new StatsState();
