export type RiskLevel = 'optimal' | 'borderline' | 'at_risk' | 'unknown';

export interface MetricRanges {
	optimal: [number, number];
	borderline: [number, number];
	at_risk: [number, number];
}

export interface MetricDefinition {
	displayName: string;
	unit: string;
	icon: string; // lucide icon name
	ranges: MetricRanges;
	/** Higher is better (e.g. HDL). Affects at_risk direction. */
	higherIsBetter?: boolean;
}

/** Map of metric_name (snake_case, lowercased) → display definition */
export const healthRegistry: Record<string, MetricDefinition> = {
	total_cholesterol: {
		displayName: 'Total Cholesterol',
		unit: 'mg/dL',
		icon: 'Droplets',
		ranges: {
			optimal:    [0,   199],
			borderline: [200, 239],
			at_risk:    [240, 9999]
		}
	},
	ldl_cholesterol: {
		displayName: 'LDL Cholesterol',
		unit: 'mg/dL',
		icon: 'TrendingDown',
		ranges: {
			optimal:    [0,   99],
			borderline: [100, 159],
			at_risk:    [160, 9999]
		}
	},
	hdl_cholesterol: {
		displayName: 'HDL Cholesterol',
		unit: 'mg/dL',
		icon: 'TrendingUp',
		higherIsBetter: true,
		ranges: {
			optimal:    [60,  9999],
			borderline: [40,  59],
			at_risk:    [0,   39]
		}
	},
	triglycerides: {
		displayName: 'Triglycerides',
		unit: 'mg/dL',
		icon: 'Activity',
		ranges: {
			optimal:    [0,   149],
			borderline: [150, 199],
			at_risk:    [200, 9999]
		}
	},
	glucose: {
		displayName: 'Glucose (Fasting)',
		unit: 'mg/dL',
		icon: 'Zap',
		ranges: {
			optimal:    [70,  99],
			borderline: [100, 125],
			at_risk:    [126, 9999]
		}
	},
	hemoglobin: {
		displayName: 'Hemoglobin',
		unit: 'g/dL',
		icon: 'Heart',
		ranges: {
			optimal:    [12,  17],
			borderline: [10,  11.9],
			at_risk:    [0,   9.9]
		}
	},
	hematocrit: {
		displayName: 'Hematocrit',
		unit: '%',
		icon: 'Percent',
		ranges: {
			optimal:    [35,  50],
			borderline: [30,  34.9],
			at_risk:    [0,   29.9]
		}
	},
	creatinine: {
		displayName: 'Creatinine',
		unit: 'mg/dL',
		icon: 'FlaskConical',
		ranges: {
			optimal:    [0.6, 1.2],
			borderline: [1.3, 1.9],
			at_risk:    [2.0, 9999]
		}
	},
	uric_acid: {
		displayName: 'Uric Acid',
		unit: 'mg/dL',
		icon: 'FlaskConical',
		ranges: {
			optimal:    [3.5, 7.2],
			borderline: [7.3, 8.9],
			at_risk:    [9.0, 9999]
		}
	},
	tsh: {
		displayName: 'TSH',
		unit: 'mIU/L',
		icon: 'Radio',
		ranges: {
			optimal:    [0.4, 4.0],
			borderline: [4.1, 10.0],
			at_risk:    [10.1, 9999]
		}
	}
};

/** Returns the risk level for a given metric value */
export function getRiskLevel(metricName: string, value: number): RiskLevel {
	const def = healthRegistry[metricName];
	if (!def) return 'unknown';

	const { ranges } = def;
	if (value >= ranges.optimal[0] && value <= ranges.optimal[1]) return 'optimal';
	if (value >= ranges.borderline[0] && value <= ranges.borderline[1]) return 'borderline';
	if (value >= ranges.at_risk[0] && value <= ranges.at_risk[1]) return 'at_risk';
	return 'unknown';
}

export const riskColors: Record<RiskLevel, string> = {
	optimal:   'text-emerald-500',
	borderline: 'text-amber-500',
	at_risk:   'text-rose-500',
	unknown:   'text-zinc-400'
};

export const riskDotColors: Record<RiskLevel, string> = {
	optimal:   'bg-emerald-500',
	borderline: 'bg-amber-500',
	at_risk:   'bg-rose-500',
	unknown:   'bg-zinc-300'
};

export const riskStrokeColors: Record<RiskLevel, string> = {
	optimal:   '#10b981',
	borderline: '#f59e0b',
	at_risk:   '#f43f5e',
	unknown:   '#a1a1aa'
};

/** Resolve display name for a metric (falls back to prettifying the key) */
export function getDisplayName(metricName: string): string {
	return healthRegistry[metricName]?.displayName
		?? metricName.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase());
}

/** Resolve unit for a metric */
export function getUnit(metricName: string): string {
	return healthRegistry[metricName]?.unit ?? '';
}

/**
 * Computes risk level from a DB-sourced reference range.
 *
 * The lab only provides a single "normal" band (`low`–`high`).  We derive
 * a borderline zone as ±20 % beyond the threshold so the three-colour system
 * is preserved:
 *
 *   - optimal   — value is within [low, high]
 *   - borderline — value is within 20 % outside the nearest threshold
 *   - at_risk   — value is more than 20 % outside
 */
export function getRiskLevelFromDbRange(
	value: number,
	range: { low: number | null; high: number | null }
): RiskLevel {
	const aboveHigh = range.high !== null && value > range.high;
	const belowLow  = range.low  !== null && value < range.low;

	if (!aboveHigh && !belowLow) return 'optimal';

	if (aboveHigh && range.high !== null) {
		return value <= range.high * 1.20 ? 'borderline' : 'at_risk';
	}
	if (belowLow && range.low !== null) {
		return value >= range.low * 0.80 ? 'borderline' : 'at_risk';
	}

	return 'at_risk';
}
