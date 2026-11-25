/// Resist past a bound instead of stopping dead: the further you pull, the less
/// it follows. Apple's rubber-banding constant (WWDC 2018, Designing Fluid Interfaces).
export function rubberband(overshoot: number, dimension: number, constant = 0.55): number {
  return (overshoot * dimension * constant) / (dimension + constant * Math.abs(overshoot))
}
