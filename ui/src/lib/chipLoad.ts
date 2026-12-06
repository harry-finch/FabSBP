// Inputs bound to <input type="number"> are numeric, or empty when cleared.
export function segmentRpm(manual: number | null | undefined, programmed: number | null | undefined) {
  const rpm = manual ?? programmed;
  if (rpm == null || !Number.isFinite(rpm) || rpm <= 0) {
    return { value: null, source: 'feedMap.rpmSourceUnavailable' } as const;
  }
  return { value: rpm, source: manual == null ? 'feedMap.rpmSourceProgrammed' : 'feedMap.rpmSourceOperator' } as const;
}

export function chipLoad(feed: number | null, rpm: number | null, flutes: number | null | undefined) {
  if (feed == null || !Number.isFinite(feed) || feed <= 0 || !rpm || rpm <= 0 || !Number.isFinite(rpm)) return null;
  if (flutes == null || !Number.isInteger(flutes) || flutes < 1 || flutes > 8) return null;
  return feed / (rpm * flutes);
}
