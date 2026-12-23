import { themeState } from './theme.svelte.ts';

export type AppStyle = 'blocky' | 'minimal' | 'professional';

export interface StyleDefinition {
	id: AppStyle;
	name: string;
	shortName: string;
	swatches: [string, string, string];
	radiusPreview: string;
}

export const APP_STYLES: readonly StyleDefinition[] = [
	{
		id: 'blocky',
		name: 'Blocky',
		shortName: 'Blocky',
		swatches: ['#ff7a00', '#1692f5', '#1b2432'],
		radiusPreview: '4px'
	},
	{
		id: 'minimal',
		name: 'Minimal',
		shortName: 'Minimal',
		swatches: ['#b8561e', '#e7e3da', '#1c1917'],
		radiusPreview: '5px'
	},
	{
		id: 'professional',
		name: 'Professional',
		shortName: 'Pro',
		swatches: ['#2563eb', '#d97706', '#0f172a'],
		radiusPreview: '4px'
	}
] as const;

export const STYLE_STORAGE_KEY = 'fth_ui_style';
export const DEFAULT_STYLE: AppStyle = 'blocky';

const VALID_STYLES = new Set<string>(APP_STYLES.map((s) => s.id));

function isAppStyle(value: string | null): value is AppStyle {
	return value !== null && VALID_STYLES.has(value);
}

class StyleState {
	current = $state<AppStyle>(DEFAULT_STYLE);
	lastChangedAt = $state(0);

	currentMeta = $derived(APP_STYLES.find((s) => s.id === this.current) ?? APP_STYLES[0]);

	init() {
		if (typeof window === 'undefined') return;
		const saved = localStorage.getItem(STYLE_STORAGE_KEY);
		if (isAppStyle(saved)) {
			this.current = saved;
		} else {
			this.current = DEFAULT_STYLE;
			localStorage.setItem(STYLE_STORAGE_KEY, DEFAULT_STYLE);
		}
		this.apply();
	}

	set(style: AppStyle) {
		if (this.current === style) return;
		this.current = style;
		this.lastChangedAt = Date.now();
		if (typeof window !== 'undefined') {
			localStorage.setItem(STYLE_STORAGE_KEY, style);
		}
		this.apply();
	}

	next() {
		const idx = APP_STYLES.findIndex((s) => s.id === this.current);
		const nextDef = APP_STYLES[(idx + 1) % APP_STYLES.length];
		this.set(nextDef.id);
	}

	prev() {
		const idx = APP_STYLES.findIndex((s) => s.id === this.current);
		const prevDef = APP_STYLES[(idx - 1 + APP_STYLES.length) % APP_STYLES.length];
		this.set(prevDef.id);
	}

	private apply() {
		if (typeof document === 'undefined') return;
		document.documentElement.setAttribute('data-style', this.current);
		themeState.apply(this.current);
	}
}

export const styleState = new StyleState();
