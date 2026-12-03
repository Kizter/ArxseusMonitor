export type ChartSeries = {
  /** Teks legenda; warna tidak pernah satu-satunya pembeda. */
  label: string;
  /** Token warna CSS, mis. `var(--color-accent)`. */
  color: string;
  dash?: string;
  values: (number | null)[];
};

type Props = {
  series: ChartSeries[];
  height?: number;
  /** Batas atas sumbu Y; bila kosong dihitung dari data. */
  yMax?: number;
  unit?: string;
  /** Indeks sampel yang ditandai (kursor pemutar ulang). */
  cursor?: number | null;
  ariaLabel: string;
};

const WIDTH = 400;
const PAD = { left: 4, right: 4, top: 6, bottom: 6 };

/** Grafik garis SVG ringan (tanpa pustaka). Nilai `null` memutus garis. */
export function LineChart({
  series,
  height = 110,
  yMax,
  unit = "",
  cursor = null,
  ariaLabel,
}: Props) {
  const count = Math.max(0, ...series.map((s) => s.values.length));
  const flat = series.flatMap((s) => s.values).filter((v): v is number => v !== null);
  const top = yMax ?? Math.max(10, Math.ceil(Math.max(0, ...flat) * 1.1));
  const innerW = WIDTH - PAD.left - PAD.right;
  const innerH = height - PAD.top - PAD.bottom;

  const x = (index: number) =>
    PAD.left + (count <= 1 ? 0 : (index / (count - 1)) * innerW);
  const y = (value: number) =>
    PAD.top + innerH - (Math.min(value, top) / top) * innerH;

  const paths = series.map((item) => {
    let d = "";
    let pen = false;
    item.values.forEach((value, index) => {
      if (value === null) {
        pen = false;
        return;
      }
      d += `${pen ? "L" : "M"}${x(index).toFixed(1)} ${y(value).toFixed(1)} `;
      pen = true;
    });
    return d.trim();
  });

  return (
    <div>
      <svg
        role="img"
        aria-label={ariaLabel}
        viewBox={`0 0 ${WIDTH} ${height}`}
        preserveAspectRatio="none"
        className="block w-full"
        style={{ height }}
      >
        {[0, 0.5, 1].map((fraction) => {
          const value = top * fraction;
          return (
            <line
              key={fraction}
              x1={PAD.left}
              x2={WIDTH - PAD.right}
              y1={y(value)}
              y2={y(value)}
              stroke="var(--color-line)"
              strokeWidth="1"
              vectorEffect="non-scaling-stroke"
            />
          );
        })}

        {paths.map((d, index) =>
          d ? (
            <path
              key={series[index].label}
              d={d}
              fill="none"
              stroke={series[index].color}
              strokeWidth="1.6"
              strokeDasharray={series[index].dash}
              strokeLinejoin="round"
              vectorEffect="non-scaling-stroke"
            />
          ) : null,
        )}

        {cursor !== null && count > 0 ? (
          <line
            x1={x(cursor)}
            x2={x(cursor)}
            y1={PAD.top}
            y2={height - PAD.bottom}
            stroke="var(--color-accent)"
            strokeWidth="1.5"
            vectorEffect="non-scaling-stroke"
          />
        ) : null}
      </svg>

      <p className="mt-0.5 text-sm text-muted">
        0 – {Math.round(top)}
        {unit ? ` ${unit}` : ""}
      </p>
      <ul className="mt-0.5 flex flex-wrap gap-x-3 gap-y-0.5">
        {series.map((item) => (
          <li key={item.label} className="flex items-center gap-1.5 text-sm text-muted">
            <svg aria-hidden="true" width="18" height="6" viewBox="0 0 18 6">
              <line
                x1="0"
                x2="18"
                y1="3"
                y2="3"
                stroke={item.color}
                strokeWidth="2"
                strokeDasharray={item.dash}
              />
            </svg>
            {item.label}
            {unit ? ` (${unit})` : ""}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Batang vertikal sederhana untuk kWh harian. */
export function BarChart({
  values,
  labels,
  ariaLabel,
  height = 90,
}: {
  values: number[];
  labels: string[];
  ariaLabel: string;
  height?: number;
}) {
  const max = Math.max(0.001, ...values);
  return (
    <div role="img" aria-label={ariaLabel}>
      <div className="flex items-end gap-1" style={{ height }}>
        {values.map((value, index) => (
          <div
            key={labels[index]}
            title={`${labels[index]}: ${value} kWh`}
            className="min-h-px flex-1 rounded-sm bg-accent"
            style={{ height: `${Math.max(2, (value / max) * 100)}%` }}
          />
        ))}
      </div>
      <div className="mt-1 flex justify-between text-sm text-muted">
        <span>{labels[0]?.slice(5)}</span>
        <span>{labels[labels.length - 1]?.slice(5)}</span>
      </div>
    </div>
  );
}
