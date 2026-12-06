import { useWindowDimensions } from 'react-native';

/** Tablets and wide windows get the side menu and multi-column layouts. */
export const WIDE = 700;
/** A phone's short side is under this, in either orientation. */
const TABLET_SHORT_SIDE = 600;

/** A tablet-sized window wide enough for the side menu (not a phone turned sideways). */
export function useWide(): boolean {
  const { width, height } = useWindowDimensions();
  return width >= WIDE && Math.min(width, height) >= TABLET_SHORT_SIDE;
}

/** How many columns of `min` px fit, between 1 and `max`. */
export function useColumns(min: number, max: number, inset = 0): number {
  const { width } = useWindowDimensions();
  return Math.max(1, Math.min(max, Math.floor((width - inset) / min)));
}
