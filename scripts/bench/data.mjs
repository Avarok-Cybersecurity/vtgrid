// Loads benchmark JSON lines (bench/run.py) and reduces them to medians per cell. The single
// source for the generated table, the charts and every number quoted elsewhere.
import { readFileSync } from 'node:fs';

export function loadRecords(files) {
  const records = files.flatMap((file) =>
    readFileSync(file, 'utf8')
      .split('\n')
      .filter((line) => line.trim() !== '')
      .map((line) => JSON.parse(line)),
  );
  if (records.length === 0) throw new Error('no benchmark records');
  const machines = new Set(records.map((r) => `${r.machine}, ${r.cores} cores, ${r.ramGB} GB, ${r.os}, Python ${r.python}`));
  if (machines.size !== 1) throw new Error(`results mix machines: ${[...machines].join(' | ')}`);
  return { records, machine: [...machines][0] };
}

export function median(values) {
  if (values.length === 0) return null;
  const s = [...values].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 === 1 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
}

const select = (records, contender, workload) =>
  records.filter((r) => r.contender === contender && r.workload === workload);

/** Median MB/s of one cell, or null when it was not measured. */
export const mbps = (records, contender, workload) => median(select(records, contender, workload).map((r) => r.MBps));

/** Median wall milliseconds to feed the whole workload in one cell. */
export const ms = (records, contender, workload) => median(select(records, contender, workload).map((r) => r.ms));

/** The screen a workload was fed into (one value per workload). */
export function screenOf(records, workload) {
  const seen = new Set(records.filter((r) => r.workload === workload).map((r) => r.screen));
  if (seen.size !== 1) throw new Error(`${workload}: screens ${[...seen].join(', ') || 'none'}`);
  return [...seen][0];
}

/** The version each contender reported; fails if a contender's records disagree. */
export function versionOf(records, contender) {
  const seen = new Set(records.filter((r) => r.contender === contender).map((r) => r.version));
  if (seen.size !== 1) throw new Error(`${contender}: versions ${[...seen].join(', ') || 'none'}`);
  return [...seen][0];
}

/** The highest 1-minute load recorded while any cell ran. */
export const maxLoad = (records) => Math.max(...records.map((r) => r.load1));

export function reps(records) {
  const counts = new Map();
  for (const r of records) {
    const key = `${r.contender}/${r.workload}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return Math.min(...counts.values());
}

const digits = (v) => (v >= 100 ? 0 : v >= 10 ? 1 : 2);
export const fmtMBps = (v) => (v === null ? '–' : `${v.toFixed(digits(v))} MB/s`);
export const fmtMs = (v) => (v === null ? '–' : v < 1 ? `${(v * 1000).toFixed(digits(v * 1000))} µs` : `${v.toFixed(digits(v))} ms`);
/** How many times faster `ours` is than `theirs`, from throughputs. */
export const fmtRatio = (ours, theirs) => (ours === null || theirs === null ? '–' : `${(ours / theirs).toFixed(2)}×`);
