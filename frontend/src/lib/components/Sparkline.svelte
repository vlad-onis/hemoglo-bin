<script lang="ts">
	interface Point {
		x: number;     // timestamp ms
		y: number;
		label: string; // shown in tooltip
	}

	interface Props {
		data: Point[];
		color?: string;          // fallback color
		pointColors?: string[];  // per-point colors (dots + gradient stops)
		/** Extra stops injected between two adjacent points. Used to route
		 *  green↔red transitions through yellow instead of interpolating in RGB. */
		extraGradStops?: { afterIndex: number; color: string }[];
		unit?: string;
		width?: number;
		height?: number;
	}

	let { data, color = '#10b981', pointColors, extraGradStops, unit = '', width = 200, height = 56 }: Props = $props();

	function fmtVal(v: number): string {
		return v % 1 === 0 ? v.toString() : v.toFixed(1);
	}

	const gradId = `grad-${Math.random().toString(36).slice(2, 9)}`;

	const PAD_X   = 6;
	const PAD_Y   = 6;
	const DOT_R   = 2.5;
	const DOT_R_H = 3.5;

	// ─── Animation timing ──────────────────────────────────────────────────────
	const STEP    = 220;
	const DOT_DUR = 240;

	const lineDuration = $derived((data.length - 1) * STEP);
	const areaDelay    = $derived(lineDuration + 150);

	// ─── Geometry ──────────────────────────────────────────────────────────────
	interface Coord { cx: number; cy: number; }
	interface Computed {
		points: Coord[];
		lineD: string;
		totalLength: number;
		area: string;
	}

	function compute(pts: Point[]): Computed {
		if (pts.length === 0) return { points: [], lineD: '', totalLength: 0, area: '' };

		const drawW = width  - PAD_X * 2;
		const drawH = height - PAD_Y * 2;

		let coords: Coord[];

		if (pts.length === 1) {
			coords = [{ cx: width / 2, cy: height / 2 }];
		} else {
			const minX = Math.min(...pts.map(p => p.x));
			const maxX = Math.max(...pts.map(p => p.x));
			const minY = Math.min(...pts.map(p => p.y));
			const maxY = Math.max(...pts.map(p => p.y));
			const xRange = maxX - minX || 1;
			const yRange = maxY - minY || 1;

			coords = pts.map(p => ({
				cx: PAD_X + ((p.x - minX) / xRange) * drawW,
				cy: PAD_Y + drawH - ((p.y - minY) / yRange) * drawH
			}));
		}

		const lineParts = coords.map((c, i) => `${i === 0 ? 'M' : 'L'}${c.cx},${c.cy}`);
		const lineD = lineParts.join(' ');

		let totalLength = 0;
		for (let i = 0; i < coords.length - 1; i++) {
			const a = coords[i], b = coords[i + 1];
			const dx = b.cx - a.cx, dy = b.cy - a.cy;
			totalLength += Math.sqrt(dx * dx + dy * dy);
		}

		const bottom = height - PAD_Y;
		const area =
			lineD +
			` L${coords[coords.length - 1].cx},${bottom}` +
			` L${coords[0].cx},${bottom} Z`;

		return { points: coords, lineD, totalLength, area };
	}

	const computed = $derived(compute(data));

	// ─── Shared horizontal gradient (line stroke + area fill) ─────────────────
	// One stop per data point at its exact x-position; SVG interpolates smoothly.
	const gradBounds = $derived((() => {
		const pts = computed.points;
		const x1 = pts[0]?.cx ?? PAD_X;
		const x2 = pts[pts.length - 1]?.cx ?? (width - PAD_X);
		return { x1, x2: x2 > x1 ? x2 : x1 + 0.01 };
	})());

	const gradStops = $derived((() => {
		const pts = computed.points;
		const range = gradBounds.x2 - gradBounds.x1;
		const toOffset = (x: number) =>
			((x - gradBounds.x1) / range * 100).toFixed(1) + '%';

		const stops: { offset: string; color: string }[] = [];
		for (let i = 0; i < pts.length; i++) {
			stops.push({ offset: toOffset(pts[i].cx), color: pointColors?.[i] ?? color });
			// Inject intermediate stop(s) at the midpoint between this and the next point
			if (i < pts.length - 1) {
				const mid = (pts[i].cx + pts[i + 1].cx) / 2;
				extraGradStops
					?.filter(s => s.afterIndex === i)
					.forEach(s => stops.push({ offset: toOffset(mid), color: s.color }));
			}
		}
		return stops;
	})());

	// ─── Hover / tooltip state ─────────────────────────────────────────────────
	let hoveredIdx = $state<number | null>(null);

	const TOOLTIP_W   = 90;
	const tooltipLeft = $derived(
		hoveredIdx !== null
			? Math.max(TOOLTIP_W / 2, Math.min(width - TOOLTIP_W / 2, computed.points[hoveredIdx].cx))
			: 0
	);
	const tooltipTop   = $derived(hoveredIdx !== null ? computed.points[hoveredIdx].cy - 36 : 0);
	const tooltipLabel = $derived(hoveredIdx !== null ? (data[hoveredIdx]?.label ?? '') : '');
</script>

<div style="position: relative; width: {width}px; overflow: visible;">
	<svg
		viewBox="0 0 {width} {height}"
		{width}
		{height}
		xmlns="http://www.w3.org/2000/svg"
		aria-hidden="true"
		style="overflow: visible; display: block;"
	>
		<defs>
			<!--
				Single horizontal gradient shared by both the line stroke and area fill.
				Each stop sits at the data point's exact x-position so the hue of the
				line and the hue of the area underneath always match.
			-->
			<linearGradient
				id="{gradId}-color"
				x1={gradBounds.x1} y1="0"
				x2={gradBounds.x2} y2="0"
				gradientUnits="userSpaceOnUse"
			>
				{#each gradStops as stop}
					<stop offset={stop.offset} stop-color={stop.color} stop-opacity="1" />
				{/each}
			</linearGradient>

			<!-- Vertical fade mask: full opacity at top, near-zero at bottom -->
			<linearGradient id="{gradId}-fade" x1="0" y1="0" x2="0" y2="1">
				<stop offset="0%"   stop-color="white" stop-opacity="1"    />
				<stop offset="100%" stop-color="white" stop-opacity="0.08" />
			</linearGradient>
			<mask id="{gradId}-mask">
				<rect x="0" y="0" width={width} height={height} fill="url(#{gradId}-fade)" />
			</mask>
		</defs>

		<!-- Area fill: same gradient as the line, faded top→bottom via mask -->
		{#if computed.area}
			<path
				d={computed.area}
				fill="url(#{gradId}-color)"
				fill-opacity="0.25"
				mask="url(#{gradId}-mask)"
				style="opacity: 0; animation: hg-areaFadeIn 400ms ease {areaDelay}ms forwards;"
			/>
		{/if}

		<!-- Line: single continuous stroke drawn with the shared gradient -->
		{#if computed.lineD && data.length > 1}
			<path
				d={computed.lineD}
				fill="none"
				stroke="url(#{gradId}-color)"
				stroke-width="1.5"
				stroke-linecap="round"
				stroke-linejoin="round"
				stroke-dasharray={computed.totalLength}
				stroke-dashoffset={computed.totalLength}
				style="animation: hg-drawSeg {lineDuration}ms linear 0ms forwards;"
			/>
		{/if}

		<!-- Dots — pop in one by one, each with its own color -->
		{#each computed.points as pt, i}
			<circle
				cx={pt.cx}
				cy={pt.cy}
				r={10}
				fill="transparent"
				role="presentation"
				style="cursor: crosshair;"
				onmouseenter={() => (hoveredIdx = i)}
				onmouseleave={() => (hoveredIdx = null)}
			/>
			<circle
				cx={pt.cx}
				cy={pt.cy}
				r={hoveredIdx === i ? DOT_R_H : DOT_R}
				fill="var(--sparkline-dot-fill, white)"
				stroke={pointColors?.[i] ?? color}
				stroke-width={hoveredIdx === i ? 2 : 1.5}
				style="
					opacity: 0;
					pointer-events: none;
					transform-box: fill-box;
					transform-origin: center;
					animation: hg-dotPop {DOT_DUR}ms cubic-bezier(0.34, 1.56, 0.64, 1) {i * STEP}ms forwards;
				"
			/>
		{/each}
	</svg>

	{#if hoveredIdx !== null}
		<div
			style="
				position: absolute;
				left: {tooltipLeft}px;
				top: {tooltipTop}px;
				transform: translateX(-50%);
				pointer-events: none;
				white-space: nowrap;
				z-index: 10;
			"
			class="bg-zinc-800 dark:bg-zinc-700 text-white px-2.5 py-1.5 rounded-lg shadow-lg
			       flex flex-col items-center gap-0.5"
		>
			<span class="text-xs font-bold leading-none">
				{fmtVal(data[hoveredIdx].y)}{unit ? '\u00a0' + unit : ''}
			</span>
			<span class="text-[10px] text-zinc-200 leading-none">{tooltipLabel}</span>
		</div>
	{/if}
</div>

<!-- Keyframes live in app.css (global) — see comment there for why. -->
