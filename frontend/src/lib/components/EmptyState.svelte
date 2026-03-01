<script lang="ts">
	import { HeartPulse } from 'lucide-svelte';
</script>

<div class="flex flex-col items-center justify-center gap-5 py-24 text-center">
	<div class="w-20 h-20 rounded-3xl bg-zinc-100 dark:bg-zinc-800
	            flex items-center justify-center text-zinc-300 dark:text-zinc-600">
		<HeartPulse size={40} strokeWidth={1.5} />
	</div>
	<div class="max-w-xs">
		<h2 class="text-lg font-semibold text-zinc-700 dark:text-zinc-300 mb-1">
			No health data yet
		</h2>
		<p class="text-sm text-zinc-400 dark:text-zinc-500 leading-relaxed">
			Start tracking your health metrics by adding measurements via the API or the MCP server.
		</p>
	</div>
</div>
