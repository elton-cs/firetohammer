const STORAGE_KEY = 'fth_gamification_v1';
const DEFAULT_DAILY_GOAL = 50;

export type ToastTone = 'brand' | 'fire' | 'sky' | 'gold';

export interface XpToastItem {
	id: number;
	label: string;
	xp: number;
	tone: ToastTone;
}

interface StoredProgress {
	xp: number;
	dailyXp: number;
	dailyGoal: number;
	streak: number;
	lastActiveDate: string | null;
	versesHeard: number;
	recordingsSubmitted: number;
	votesCast: number;
}

function todayKey(): string {
	const d = new Date();
	const y = d.getFullYear();
	const m = String(d.getMonth() + 1).padStart(2, '0');
	const day = String(d.getDate()).padStart(2, '0');
	return `${y}-${m}-${day}`;
}

function yesterdayKey(): string {
	const d = new Date(Date.now() - 86_400_000);
	const y = d.getFullYear();
	const m = String(d.getMonth() + 1).padStart(2, '0');
	const day = String(d.getDate()).padStart(2, '0');
	return `${y}-${m}-${day}`;
}

class GamificationState {
	xp = $state(0);
	dailyXp = $state(0);
	dailyGoal = $state(DEFAULT_DAILY_GOAL);
	streak = $state(0);
	lastActiveDate = $state<string | null>(null);
	versesHeard = $state(0);
	recordingsSubmitted = $state(0);
	votesCast = $state(0);
	toasts = $state<XpToastItem[]>([]);

	private nextToastId = 1;
	private initialized = false;

	dailyPct = $derived(
		this.dailyGoal > 0 ? Math.min(100, Math.round((this.dailyXp / this.dailyGoal) * 100)) : 0
	);
	goalComplete = $derived(this.dailyXp >= this.dailyGoal);

	init() {
		if (this.initialized || typeof localStorage === 'undefined') return;
		this.initialized = true;

		try {
			const raw = localStorage.getItem(STORAGE_KEY);
			if (!raw) return;
			const parsed = JSON.parse(raw) as Partial<StoredProgress>;
			this.xp = typeof parsed.xp === 'number' ? parsed.xp : 0;
			this.dailyGoal =
				typeof parsed.dailyGoal === 'number' && parsed.dailyGoal > 0
					? parsed.dailyGoal
					: DEFAULT_DAILY_GOAL;
			this.versesHeard = typeof parsed.versesHeard === 'number' ? parsed.versesHeard : 0;
			this.recordingsSubmitted =
				typeof parsed.recordingsSubmitted === 'number' ? parsed.recordingsSubmitted : 0;
			this.votesCast = typeof parsed.votesCast === 'number' ? parsed.votesCast : 0;
			this.lastActiveDate =
				typeof parsed.lastActiveDate === 'string' ? parsed.lastActiveDate : null;

			const today = todayKey();
			const yesterday = yesterdayKey();
			if (this.lastActiveDate === today) {
				this.dailyXp = typeof parsed.dailyXp === 'number' ? parsed.dailyXp : 0;
				this.streak = typeof parsed.streak === 'number' ? parsed.streak : 0;
			} else if (this.lastActiveDate === yesterday) {
				this.dailyXp = 0;
				this.streak = typeof parsed.streak === 'number' ? parsed.streak : 0;
			} else {
				this.dailyXp = 0;
				this.streak = 0;
			}
		} catch {
			// Ignore corrupted localStorage state
		}
	}

	private persist() {
		if (typeof localStorage === 'undefined') return;
		try {
			const data: StoredProgress = {
				xp: this.xp,
				dailyXp: this.dailyXp,
				dailyGoal: this.dailyGoal,
				streak: this.streak,
				lastActiveDate: this.lastActiveDate,
				versesHeard: this.versesHeard,
				recordingsSubmitted: this.recordingsSubmitted,
				votesCast: this.votesCast
			};
			localStorage.setItem(STORAGE_KEY, JSON.stringify(data));
		} catch {
			// Ignore quota errors
		}
	}

	private pushToast(label: string, xp: number, tone: ToastTone) {
		const id = this.nextToastId++;
		this.toasts = [...this.toasts.slice(-2), { id, label, xp, tone }];
		setTimeout(() => {
			this.toasts = this.toasts.filter((t) => t.id !== id);
		}, 2800);
	}

	awardXp(
		amount: number,
		label: string,
		tone: ToastTone = 'brand',
		options?: { silent?: boolean }
	) {
		if (!this.initialized) this.init();

		const today = todayKey();
		const yesterday = yesterdayKey();

		if (this.lastActiveDate !== today) {
			if (this.lastActiveDate === yesterday) {
				this.streak = Math.max(1, this.streak + 1);
			} else {
				this.streak = 1;
			}
			this.dailyXp = 0;
			this.lastActiveDate = today;
		}

		const wasComplete = this.dailyXp >= this.dailyGoal;
		this.xp += amount;
		this.dailyXp += amount;
		this.persist();

		if (!options?.silent) {
			this.pushToast(label, amount, tone);
		}

		if (!wasComplete && this.dailyXp >= this.dailyGoal) {
			setTimeout(() => {
				this.pushToast('Daily Goal Complete!', 0, 'gold');
			}, 450);
		}
	}

	recordVerseHeard() {
		this.versesHeard += 1;
		this.awardXp(2, 'Verse Heard', 'sky', { silent: true });
	}

	recordSubmission(isFirstFire: boolean) {
		this.recordingsSubmitted += 1;
		if (isFirstFire) {
			this.awardXp(35, 'First Fire Lit!', 'fire');
		} else {
			this.awardXp(25, 'Flame Fanned!', 'brand');
		}
	}

	recordVote() {
		this.votesCast += 1;
		this.awardXp(5, 'Community Vote', 'brand');
	}
}

export const gamificationState = new GamificationState();
