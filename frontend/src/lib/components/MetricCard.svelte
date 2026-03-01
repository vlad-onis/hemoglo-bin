<script lang="ts">
	import {
		Activity, Droplets, TrendingDown, TrendingUp,
		Zap, Heart, Percent, FlaskConical, Radio,
		BarChart2
	} from 'lucide-svelte';
	import Sparkline from './Sparkline.svelte';
	import {
		healthRegistry,
		getRiskLevel, getRiskLevelFromDbRange,
		riskDotColors, riskColors, riskStrokeColors,
		getDisplayName, getUnit, type RiskLevel
	} from '$lib/healthRegistry';
	import type { ApiRange } from '$lib/api';
	import { formatFullDate } from '$lib/transforms';
	import type { Measurement } from '$lib/transforms';

	interface Props {
		metricName: string;
		entries: Measurement[];
		latest: Measurement;
		/** Reference range from the DB, if available. Takes priority over the hardcoded registry. */
		range?: ApiRange | null;
	}

	let { metricName, entries, latest, range = null }: Props = $props();

	const iconMap: Record<string, typeof Activity> = {
		Droplets, TrendingDown, TrendingUp, Activity,
		Zap, Heart, Percent, FlaskConical, Radio, BarChart2
	};

	const def = $derived(healthRegistry[metricName]);
	const IconComponent = $derived(def?.icon ? (iconMap[def.icon] ?? BarChart2) : BarChart2);
	const displayName = $derived(getDisplayName(metricName));
	const unit = $derived(getUnit(metricName));

	// Prefer DB range for risk level; fall back to hardcoded registry
	const riskLevel = $derived<RiskLevel>(
		range
			? getRiskLevelFromDbRange(latest.value, range)
			: getRiskLevel(metricName, latest.value)
	);

	const dotClass = $derived(riskDotColors[riskLevel]);
	const valueColorClass = $derived(riskColors[riskLevel]);
	const strokeColor = $derived(riskStrokeColors[riskLevel]);
	const latestDate = $derived(formatFullDate(latest.recorded_at));

	const sparkData = $derived(
		entries.map(e => ({
			x: new Date(e.recorded_at).getTime(),
			y: e.value,
			label: formatFullDate(e.recorded_at)
		}))
	);

	// Per-point colors: each entry gets its own risk-based color (dots + gradient stops)
	const pointRisks = $derived(
		entries.map(e =>
			range ? getRiskLevelFromDbRange(e.value, range) : getRiskLevel(metricName, e.value)
		)
	);
	const pointColors = $derived(pointRisks.map(r => riskStrokeColors[r]));

	// When jumping green↔red, route the gradient through yellow at the midpoint.
	const extraGradStops = $derived(
		pointRisks.flatMap((r, i) => {
			if (i === pointRisks.length - 1) return [];
			const r2 = pointRisks[i + 1];
			const skip = (r === 'optimal' && r2 === 'at_risk') || (r === 'at_risk' && r2 === 'optimal');
			return skip ? [{ afterIndex: i, color: riskStrokeColors.borderline }] : [];
		})
	);

	/** Normal range label — DB range takes priority, falls back to hardcoded registry */
	const normalRange = $derived((() => {
		if (range) {
			const u = range.unit || latest.unit || unit;
			if (range.low !== null && range.high !== null)
				return { text: `${range.low} – ${range.high}`, unit: u };
			if (range.high !== null)
				return { text: `< ${range.high}`, unit: u };
			if (range.low !== null)
				return { text: `≥ ${range.low}`, unit: u };
			return null;
		}
		if (!def) return null;
		const [lo, hi] = def.ranges.optimal;
		const loStr = lo === 0 ? '0' : lo.toString();
		const hiStr = hi >= 9999 ? null : hi.toString();
		const u = latest.unit || unit;
		if (hiStr === null) return { text: `≥ ${loStr}`, unit: u };
		return { text: `${loStr} – ${hiStr}`, unit: u };
	})());

	function fmt(v: number): string {
		return v % 1 === 0 ? v.toString() : v.toFixed(1);
	}
</script>

<article
	class="bg-white dark:bg-zinc-900 border border-zinc-200/60 dark:border-zinc-700/50
	       rounded-2xl p-5 flex flex-col gap-3
	       hover:shadow-lg dark:hover:shadow-zinc-800/60 transition-all duration-300 cursor-default"
>
	<!-- Header: icon + label + date -->
	<div class="flex items-start justify-between">
		<div class="flex items-center gap-2.5">
			<div class="w-9 h-9 rounded-xl bg-zinc-100 dark:bg-zinc-800
			            flex items-center justify-center text-zinc-500 dark:text-zinc-400 shrink-0">
				<IconComponent size={18} />
			</div>
			<div>
				<p class="text-xs font-medium text-zinc-400 dark:text-zinc-500 uppercase tracking-wide leading-none">
					{displayName}
				</p>
				<p class="text-[11px] text-zinc-300 dark:text-zinc-600 mt-0.5">{latestDate}</p>
			</div>
		</div>

		<!-- Risk indicator dot -->
		<span class="w-2.5 h-2.5 rounded-full {dotClass} mt-1 shrink-0"></span>
	</div>

	<!-- Main value -->
	<div class="flex items-baseline gap-1.5">
		<span class="text-3xl font-bold tracking-tight {valueColorClass}">
			{fmt(latest.value)}
		</span>
		<span class="text-sm font-medium text-zinc-400 dark:text-zinc-500">
			{latest.unit || unit}
		</span>
	</div>

	<!-- Normal range -->
	{#if normalRange}
		<div class="flex items-center gap-1.5 -mt-1">
			<span class="text-[11px] text-zinc-400 dark:text-zinc-600 font-medium">Normal range</span>
			<span class="text-[11px] font-semibold text-zinc-500 dark:text-zinc-400">
				{normalRange.text}
			</span>
			<span class="text-[11px] text-zinc-300 dark:text-zinc-600">{normalRange.unit}</span>
		</div>
	{/if}

	<!-- Sparkline -->
	<div class="w-full overflow-visible -mx-1 mt-1">
		<Sparkline data={sparkData} color={strokeColor} {pointColors} {extraGradStops} unit={latest.unit || unit} width={260} height={56} />
	</div>

	<!-- Reading count -->
	<p class="text-[11px] text-zinc-300 dark:text-zinc-600 -mt-1">
		{entries.length} reading{entries.length !== 1 ? 's' : ''} recorded
	</p>
</article>
