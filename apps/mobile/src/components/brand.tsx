/**
 * The Helix signature of openhelix.dev: the pixel-art sunset (its sun following the time of
 * day), two-tone headlines, and dark panels with the horizon band along their bottom.
 */
import { sunForHour, sunsetPixels } from '@helix-study/shared';
import { memo, useMemo, useState, type ReactNode } from 'react';
import { useWindowDimensions, View, type LayoutChangeEvent, type StyleProp, type ViewStyle } from 'react-native';
import Animated, { FadeInDown } from 'react-native-reanimated';
import Svg, { Defs, LinearGradient, Rect, Stop } from 'react-native-svg';
import { useApp } from '../lib/app';
import { useWide } from '../lib/layout';
import { brand, radius, space, type } from '../lib/theme';
import { FocusCard } from './FocusCard';
import { Txt } from './ui';

/** One logical pixel of the illustration, in screen points. */
const PIXEL = 5;

function Scene({ width, height, hour, horizon, sunR }: { width: number; height: number; hour: number; horizon: number; sunR: number }) {
  // Same-coloured pixels of a row are one rectangle: a few hundred shapes, not thousands.
  const rects = useMemo(() => {
    const w = Math.ceil(width / PIXEL);
    const h = Math.ceil(height / PIXEL);
    const px = sunsetPixels(w, h, { horizon, sunR, ...sunForHour(hour) });
    const out: { x: number; y: number; n: number; fill: string }[] = [];
    for (let y = 0; y < h; y++) {
      let x = 0;
      while (x < w) {
        const k = (y * w + x) * 3;
        const [r, g, b] = [px[k], px[k + 1], px[k + 2]];
        let n = 1;
        while (x + n < w && px[k + n * 3] === r && px[k + n * 3 + 1] === g && px[k + n * 3 + 2] === b) n++;
        out.push({ x, y, n, fill: `rgb(${r},${g},${b})` });
        x += n;
      }
    }
    return { w, h, out };
  }, [width, height, hour, horizon, sunR]);
  return (
    <Svg width={width} height={height} viewBox={`0 0 ${rects.w} ${rects.h}`} preserveAspectRatio="none">
      {rects.out.map((r, i) => (
        <Rect key={i} x={r.x} y={r.y} width={r.n + 0.05} height={1.05} fill={r.fill} />
      ))}
    </Svg>
  );
}
const MemoScene = memo(Scene);

/** The sunset in a rounded card; its sun stands where it does at this hour. */
export function PixelSunset({
  height,
  horizon = 0.78,
  sunR = 0.16,
  style,
}: {
  height: number;
  horizon?: number;
  sunR?: number;
  style?: StyleProp<ViewStyle>;
}) {
  const { colors } = useApp();
  const [width, setWidth] = useState(0);
  // The hour when the screen opened (the scene doesn't need to move while it's shown).
  const [hour] = useState(() => new Date().getHours());
  return (
    <View
      accessible={false}
      onLayout={(e: LayoutChangeEvent) => setWidth(Math.round(e.nativeEvent.layout.width))}
      style={[{ height, borderRadius: radius.lg, overflow: 'hidden', backgroundColor: brand.ink, borderWidth: 1, borderColor: colors.hairline }, style]}
    >
      {width > 0 && <MemoScene width={width} height={height} hour={hour} horizon={horizon} sunR={sunR} />}
    </View>
  );
}

/** A headline in two tones, like the site's: the second part in the accent. */
export function TwoTone({ lead, accent, size = 'title' }: { lead: string; accent: string; size?: 'title' | 'display' }) {
  const { colors } = useApp();
  return (
    <Txt variant={size} accessibilityRole="header">
      {lead} <Txt variant={size} color={colors.ink.accent}>{accent}</Txt>
    </Txt>
  );
}

/**
 * The top of a section: eyebrow, two-tone headline and the focus timer, side by side when the
 * section is 600 px wide. Narrower (phones upright, the notes pane of tablets), only the timer:
 * the header already names the section. Phones held sideways (under 500 px high) skip it, so
 * the content keeps the little height there is.
 */
export function SectionHero({ eyebrow, lead, accent }: { eyebrow: string; lead: string; accent: string }) {
  const wide = useWide();
  const short = useWindowDimensions().height < 500;
  const [width, setWidth] = useState(0);
  const row = width >= 600;
  if (short) return null;
  return (
    <Animated.View
      entering={FadeInDown.duration(400)}
      onLayout={(e: LayoutChangeEvent) => setWidth(e.nativeEvent.layout.width)}
      style={{ flexDirection: 'row', gap: space(4), alignItems: 'center', paddingBottom: space(2) }}
    >
      {row && (
        <View style={{ flex: 1, gap: space(1) }}>
          <Txt variant="eyebrow">{eyebrow}</Txt>
          <TwoTone lead={lead} accent={accent} />
        </View>
      )}
      <FocusCard height={wide ? 108 : 96} style={row ? { width: 320 } : { flex: 1 }} />
    </Animated.View>
  );
}

/** A dark panel with the brand gradient along its bottom, as a horizon. */
export function HorizonPanel({ children }: { children: ReactNode }) {
  const BAND = 120;
  return (
    <View style={{ backgroundColor: brand.ink, borderRadius: radius.lg, overflow: 'hidden' }}>
      <View style={{ padding: space(5), paddingBottom: BAND, gap: space(3) }}>{children}</View>
      <Svg width="100%" height={BAND} style={{ position: 'absolute', left: 0, right: 0, bottom: 0 }} pointerEvents="none">
        <Defs>
          <LinearGradient id="horizon" x1="0" y1="0" x2="0" y2="1">
            <Stop offset="0" stopColor={brand.ink} />
            <Stop offset="0.5" stopColor={brand.rust} />
            <Stop offset="0.8" stopColor={brand.red} />
            <Stop offset="1" stopColor={brand.blush} />
          </LinearGradient>
        </Defs>
        <Rect x="0" y="0" width="100%" height={BAND} fill="url(#horizon)" />
      </Svg>
    </View>
  );
}

/** Text on a horizon panel (always light: the panel is ink in both themes). */
export function PanelText({ children, variant = 'body', muted }: { children: ReactNode; variant?: keyof typeof type; muted?: boolean }) {
  return (
    <Txt variant={variant} color={muted ? brand.amberMuted : brand.amber}>
      {children}
    </Txt>
  );
}
