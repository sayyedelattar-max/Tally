/**
 * The TidyPlay symbol on a 256 x 256 grid: a thin-line TV with an antenna, signal arcs, and a T whose gray "echo" bar
 * suggests a signal trail. Single source for the header, welcome and launch screens, empty states and the favicon.
 * To change the symbol, replace these paths and branding/tidyplay-icon.svg (the same drawing as the app icon).
 */
export const MARK = {
  antenna: 'M90 54 L120 84 L164 54',
  arcInner: 'M167 36 A 22 22 0 0 1 182 51',
  arcOuter: 'M172 23 A 36 36 0 0 1 196 47',
  tv: 'M120 84 H74 C56 84 44 96 44 114 V178 C44 196 56 208 74 208 H182 C200 208 212 196 212 178 V114 C212 96 200 84 182 84 H144',
  tStem: 'M128 184 V124',
  tBar: 'M96 124 H160',
  tAccent: 'M97 140 H117',
};
