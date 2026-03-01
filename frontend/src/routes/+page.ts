import type { PageLoad } from './$types';
import { fetchAllMeasurements, fetchRanges } from '$lib/api';

// Disable SSR — the backend is a local service not reachable at build time
export const ssr = false;

export const load: PageLoad = async () => {
	// Fetch measurements and ranges in parallel; degrade gracefully if backend is down
	const [measurements, ranges] = await Promise.all([
		fetchAllMeasurements().catch(() => []),
		fetchRanges().catch(() => [])
	]);
	return { measurements, ranges };
};
