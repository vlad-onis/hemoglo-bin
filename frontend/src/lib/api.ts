import type { Measurement } from './transforms';

const BASE = '/api';

// ── Measurements ──────────────────────────────────────────────────────────────

export async function fetchAllMeasurements(): Promise<Measurement[]> {
	const res = await fetch(`${BASE}/measurements`);
	if (!res.ok) throw new Error(`Failed to fetch measurements: ${res.status}`);
	return res.json();
}

export async function fetchMeasurementsByName(name: string): Promise<Measurement[]> {
	const res = await fetch(`${BASE}/measurements?name=${encodeURIComponent(name)}`);
	if (!res.ok) throw new Error(`Failed to fetch measurements: ${res.status}`);
	return res.json();
}

export async function fetchSummary(): Promise<string[]> {
	const res = await fetch(`${BASE}/measurements/summary`);
	if (!res.ok) throw new Error(`Failed to fetch summary: ${res.status}`);
	return res.json();
}

export async function deleteMeasurement(id: string): Promise<void> {
	const res = await fetch(`${BASE}/measurements/${id}`, { method: 'DELETE' });
	if (!res.ok) throw new Error(`Failed to delete measurement: ${res.status}`);
}

// ── Reference ranges ──────────────────────────────────────────────────────────

/** A reference range as returned by `GET /api/ranges`. */
export interface ApiRange {
	id: string;
	metric_name: string;
	unit: string;
	/** Lower bound of the normal range, or null for ranges like `< 200`. */
	low: number | null;
	/** Upper bound of the normal range, or null for ranges like `≥ 40`. */
	high: number | null;
	created_at: string;
}

export async function fetchRanges(): Promise<ApiRange[]> {
	const res = await fetch(`${BASE}/ranges`);
	if (!res.ok) throw new Error(`Failed to fetch ranges: ${res.status}`);
	return res.json();
}
