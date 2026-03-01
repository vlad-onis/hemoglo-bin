export interface Measurement {
	id: string;
	metric_name: string;
	value: number;
	unit: string;
	recorded_at: string; // ISO 8601
	created_at: string;
}

export interface MetricHistory {
	metricName: string;
	entries: Measurement[];
	latest: Measurement;
}

/**
 * Groups a flat measurements array by metric_name.
 * Within each group, entries are sorted ascending by recorded_at.
 */
export function groupByMetric(measurements: Measurement[]): Map<string, MetricHistory> {
	const map = new Map<string, Measurement[]>();

	for (const m of measurements) {
		const list = map.get(m.metric_name) ?? [];
		list.push(m);
		map.set(m.metric_name, list);
	}

	const result = new Map<string, MetricHistory>();

	for (const [name, entries] of map.entries()) {
		const sorted = entries.slice().sort(
			(a, b) => new Date(a.recorded_at).getTime() - new Date(b.recorded_at).getTime()
		);
		result.set(name, {
			metricName: name,
			entries: sorted,
			latest: sorted[sorted.length - 1]
		});
	}

	return result;
}

/** Format a recorded_at ISO string to a short date like "Jan 2024" */
export function formatDate(isoString: string): string {
	return new Date(isoString).toLocaleDateString('en-US', {
		month: 'short',
		year: 'numeric'
	});
}

/** Format a recorded_at ISO string to a short date like "Mar 1, 2026" */
export function formatFullDate(isoString: string): string {
	return new Date(isoString).toLocaleDateString('en-US', {
		month: 'short',
		day: 'numeric',
		year: 'numeric'
	});
}
