<script lang="ts">
	import { Moon, Sun } from 'lucide-svelte';
	import { browser } from '$app/environment';
	import MetricCard from '$lib/components/MetricCard.svelte';
	import EmptyState from '$lib/components/EmptyState.svelte';
	import { groupByMetric } from '$lib/transforms';
	import type { ApiRange } from '$lib/api';
	import type { PageData } from './$types';

	// ─── Data from load function ───────────────────────────────────────────────
	let { data }: { data: PageData } = $props();

	const grouped = $derived(groupByMetric(data.measurements));
	const metrics = $derived([...grouped.values()]);

	/** Quick lookup: metric_name → ApiRange from the DB */
	const rangeMap = $derived(
		new Map<string, ApiRange>(data.ranges.map((r: ApiRange) => [r.metric_name, r]))
	);

	// ─── Dark mode ────────────────────────────────────────────────────────────
	let dark = $state(browser ? (localStorage.getItem('hg-theme') ?? 'dark') === 'dark' : true);

	$effect(() => {
		document.documentElement.classList.toggle('dark', dark);
		localStorage.setItem('hg-theme', dark ? 'dark' : 'light');
	});
</script>

<div class="min-h-screen bg-zinc-50 dark:bg-zinc-950 transition-colors duration-300 px-4 py-8 sm:px-8">

	<!-- Page header -->
	<header class="max-w-6xl mx-auto mb-8 flex items-start justify-between">
		<div>
			<h1 class="text-2xl font-bold text-zinc-800 dark:text-zinc-100 tracking-tight">
				Health Dashboard
			</h1>
			<p class="text-sm text-zinc-400 dark:text-zinc-500 mt-1">
				Your personal health metrics at a glance
			</p>
		</div>

		<!-- Dark mode toggle -->
		<button
			onclick={() => (dark = !dark)}
			aria-label={dark ? 'Switch to light mode' : 'Switch to dark mode'}
			class="mt-1 w-9 h-9 rounded-xl flex items-center justify-center
			       bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400
			       hover:bg-zinc-200 dark:hover:bg-zinc-700 transition-colors"
		>
			{#if dark}
				<Sun size={18} />
			{:else}
				<Moon size={18} />
			{/if}
		</button>
	</header>

	<!-- Grid / empty state -->
	<main class="max-w-6xl mx-auto">
		{#if metrics.length === 0}
			<EmptyState />
		{:else}
			<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
				{#each metrics as metric (metric.metricName)}
					<MetricCard
						metricName={metric.metricName}
						entries={metric.entries}
						latest={metric.latest}
						range={rangeMap.get(metric.metricName) ?? null}
					/>
				{/each}
			</div>
		{/if}
	</main>
</div>
