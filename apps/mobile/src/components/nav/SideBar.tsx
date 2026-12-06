/**
 * The tab bar of wide screens: a navigation rail (icon over a short label, as Keep or Gmail on
 * tablets) floating on the left, off the edges, with the app's icon on top and Settings at the
 * bottom. It stays narrow so the notes list and the editor get the width. A red mark slides to the open section, and water
 * rests at the bottom, its surface always moving (as on the computer).
 */
import type { BottomTabBarProps } from 'expo-router/build/layouts/Tabs';
import { useEffect, useState } from 'react';
import { Image, Pressable, View } from 'react-native';
import Animated, {
  useAnimatedProps,
  useAnimatedStyle,
  useFrameCallback,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from 'react-native-reanimated';
import Svg, { Path } from 'react-native-svg';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useApp } from '../../lib/app';
import { motion, radius, space } from '../../lib/theme';
import { Txt } from '../ui';

const ITEM = 60;
const RAIL = 84;
const BOTTOM = ['settings'];

export function SideBar({ state, descriptors, emitter, navigateToTab }: BottomTabBarProps) {
  const { colors, t } = useApp();
  const insets = useSafeAreaInsets();
  const [tops, setTops] = useState<Record<string, number>>({});
  // Settings sit in their own group at the bottom: its offset is added to their position.
  const [bottomTop, setBottomTop] = useState(0);
  const active = state.routes[state.index]!;
  const markTop = tops[active.key] === undefined ? undefined : tops[active.key]! + (BOTTOM.includes(active.name) ? bottomTop : 0);

  // The mark's position lives on the UI thread; it slides there when the section changes.
  const y = useSharedValue(-1);
  useEffect(() => {
    if (markTop === undefined) return;
    // First placement jumps; later ones slide.
    y.set(y.get() < 0 ? markTop : withTiming(markTop, { duration: motion.panel }));
  }, [markTop, y]);
  const mark = useAnimatedStyle(() => ({ opacity: y.value < 0 ? 0 : 1, transform: [{ translateY: Math.max(0, y.value) }] }));

  const item = (route: (typeof state.routes)[number]) => {
    const { options } = descriptors[route.key]!;
    const focused = route.key === active.key;
    const color = focused ? colors.text : colors.muted;
    const label = typeof options.title === 'string' ? options.title : route.name;
    const press = () => {
      const event = emitter.emit({ type: 'tabPress', target: route.key, canPreventDefault: true });
      if (!focused && !event.defaultPrevented) navigateToTab(route.key);
    };
    return (
      <Pressable
        key={route.key}
        accessibilityRole="tab"
        accessibilityState={{ selected: focused }}
        accessibilityLabel={label}
        onPress={press}
        onLayout={(e) => {
          const y = e.nativeEvent.layout.y;
          setTops((cur) => (cur[route.key] === y ? cur : { ...cur, [route.key]: y }));
        }}
        style={({ pressed }) => ({
          height: ITEM,
          alignItems: 'center',
          justifyContent: 'center',
          gap: 2,
          borderRadius: radius.md,
          backgroundColor: focused ? colors.selected : pressed ? colors.fill : 'transparent',
        })}
      >
        {options.tabBarIcon?.({ focused, color, size: 22 })}
        <Txt variant="caption" color={color} numberOfLines={1} style={{ fontSize: 11, maxWidth: RAIL - space(2) }}>
          {label}
        </Txt>
      </Pressable>
    );
  };

  const main = state.routes.filter((r) => !BOTTOM.includes(r.name));
  const bottom = state.routes.filter((r) => BOTTOM.includes(r.name));

  return (
    <View
      style={{
        width: RAIL,
        margin: space(3),
        marginTop: insets.top + space(3),
        marginBottom: insets.bottom + space(3),
        padding: space(1.5),
        borderRadius: radius.lg,
        backgroundColor: colors.panel,
        overflow: 'hidden',
      }}
    >
      <Water />
      <View style={{ alignItems: 'center', paddingVertical: space(2), marginBottom: space(3) }}>
        <Image source={require('../../../assets/icon.png')} style={{ width: 32, height: 32 }} accessibilityLabel={t.appName} accessibilityIgnoresInvertColors />
      </View>
      {/* The tab list and its sliding mark share one positioned box. */}
      <View style={{ flex: 1 }}>
        <View style={{ gap: space(1) }}>{main.map(item)}</View>
        <View style={{ flex: 1 }} />
        <View style={{ gap: space(1) }} onLayout={(e) => setBottomTop(e.nativeEvent.layout.y)}>
          {bottom.map(item)}
        </View>
        {/* Drawn last, so it sits over the selected entry's background. */}
        <Animated.View
          pointerEvents="none"
          style={[{ position: 'absolute', left: 0, top: 16, width: 3, height: ITEM - 32, borderRadius: 2, backgroundColor: colors.ink.accent, zIndex: 1 }, mark]}
        />
      </View>
    </View>
  );
}

const WATER = 72;
const AnimatedPath = Animated.createAnimatedComponent(Path);

/** A wave across `w`, its rest line at `level` from the top, as an SVG path (filled to the bottom, or the line alone). */
function wave(w: number, level: number, t: number, closed: boolean) {
  'worklet';
  let d = '';
  for (let x = 0; ; x = Math.min(w, x + 4)) {
    const y = level + 5 * (0.6 * Math.sin(x * 0.09 + t * 3) + 0.4 * Math.sin(x * 0.17 - t * 2.1));
    d += `${x === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`;
    if (x >= w) break;
  }
  return closed ? `${d} L${w} ${WATER} L0 ${WATER} Z` : d;
}

/** Two waves at the bottom of the menu, one behind the other, and a bright crest. */
function Water() {
  const { colors, motion } = useApp();
  const still = useReducedMotion() || !motion;
  const [width, setWidth] = useState(0);
  const t = useSharedValue(0);
  const frames = useFrameCallback((frame) => {
    t.value = frame.timeSinceFirstFrame / 1000;
  }, false);
  // Turned off in Settings (or by the system): the waves stand still, and cost nothing.
  useEffect(() => frames.setActive(!still), [frames, still]);
  const back = useAnimatedProps(() => ({ d: wave(width, 34, t.value * 0.8 + 1.7, true) }));
  const front = useAnimatedProps(() => ({ d: wave(width, 38, t.value, true) }));
  const crest = useAnimatedProps(() => ({ d: wave(width, 38, t.value, false) }));
  return (
    <View
      pointerEvents="none"
      onLayout={(e) => setWidth(e.nativeEvent.layout.width)}
      style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: WATER }}
    >
      {width > 0 && (
        <Svg width={width} height={WATER}>
          <AnimatedPath animatedProps={back} fill={colors.accent} fillOpacity={0.1} />
          <AnimatedPath animatedProps={front} fill={colors.accent} fillOpacity={0.2} />
          <AnimatedPath animatedProps={crest} fill="none" stroke={colors.ink.accent} strokeOpacity={0.35} strokeWidth={1.5} />
        </Svg>
      )}
    </View>
  );
}
