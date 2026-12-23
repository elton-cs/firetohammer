export type AppStyle =
	'original' | 'brutalist' | 'minimal' | 'colorful' | 'blocky' | 'professional';

export interface StyleDefinition {
	id: AppStyle;
	name: string;
	shortName: string;
	tagline: string;
	swatches: [string, string, string];
	radiusPreview: string;
}

export const APP_STYLES: readonly StyleDefinition[] = [
	{
		id: 'original',
		name: 'Original',
		shortName: 'Original',
		tagline: 'Clean borderless baseline',
		swatches: ['#ff9600', '#58cc02', '#1cb0f6'],
		radiusPreview: '6px'
	},
	{
		id: 'brutalist',
		name: 'Brutalist',
		shortName: 'Brutalist',
		tagline: 'Raw ink borders, hard shadows, sharp press',
		swatches: ['#ff3d00', '#ffe600', '#111111'],
		radiusPreview: '0px'
	},
	{
		id: 'minimal',
		name: 'Minimal',
		shortName: 'Minimal',
		tagline: 'Quiet editorial paper & serif scripture',
		swatches: ['#c2591a', '#e7e3da', '#2d2a26'],
		radiusPreview: '5px'
	},
	{
		id: 'colorful',
		name: 'Colorful',
		shortName: 'Colorful',
		tagline: 'Radiant gradients, soft glows, springy motion',
		swatches: ['#ff5e62', '#8b5cf6', '#06d6a0'],
		radiusPreview: '999px'
	},
	{
		id: 'blocky',
		name: 'Blocky',
		shortName: 'Blocky',
		tagline: 'Chunky 3D keycaps & tactile brick lips',
		swatches: ['#ff7a00', '#2ec434', '#1692f5'],
		radiusPreview: '4px'
	},
	{
		id: 'professional',
		name: 'Professional',
		shortName: 'Pro',
		tagline: 'Crisp studio slate & refined elevation',
		swatches: ['#2563eb', '#d97706', '#0f172a'],
		radiusPreview: '4px'
	}
] as const;

export const STYLE_STORAGE_KEY = 'fth_ui_style';

const VALID_STYLES = new Set<string>(APP_STYLES.map((s) => s.id));

function isAppStyle(value: string | null): value is AppStyle {
	return value !== null && VALID_STYLES.has(value);
}

class StyleState {
	current = $state<AppStyle>('original');
	lastChangedAt = $state(0);

	currentMeta = $derived(APP_STYLES.find((s) => s.id === this.current) ?? APP_STYLES[0]);

	init() {
		if (typeof window === 'undefined') return;
		const saved = localStorage.getItem(STYLE_STORAGE_KEY);
		if (isAppStyle(saved)) {
			this.current = saved;
		} else {
			this.current = 'original';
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
		if (this.current === 'original') {
			document.documentElement.removeAttribute('data-style');
		} else {
			document.documentElement.setAttribute('data-style', this.current);
		}
	}
}

export const styleState = new StyleState();
