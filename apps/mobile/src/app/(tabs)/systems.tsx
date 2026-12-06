import { methodsForGoals, type StudyMethod } from '@helix-study/shared';
import { router } from 'expo-router';
import { Pressable, View } from 'react-native';
import Animated, { useAnimatedStyle, useSharedValue, withTiming } from 'react-native-reanimated';
import { TwoTone } from '../../components/brand';
import { MethodBook } from '../../components/systems/MethodBook';
import { Eyebrow, Grid, Screen, Txt } from '../../components/ui';
import { useApp } from '../../lib/app';
import { useColumns, useWide } from '../../lib/layout';
import { motion as timing, radius, space } from '../../lib/theme';

export default function Systems() {
  const { t, user } = useApp();
  const wide = useWide();
  const columns = Math.max(2, useColumns(185, 5, (wide ? 108 : 0) + space(10)));
  const shelf = methodsForGoals(user?.profile?.goals ?? []);

  return (
    <Screen edges={[]} wide>
      <View style={{ gap: space(1) }}>
        <Eyebrow>{t.heroSystems[0]}</Eyebrow>
        <TwoTone lead={t.heroSystems[1]} accent={t.heroSystems[2]} />
      </View>
      <Grid columns={columns} gap={space(2)}>
        {shelf.map((method) => <BookTile key={method.id} method={method} />)}
      </Grid>
    </Screen>
  );
}

function BookTile({ method }: { method: StudyMethod }) {
  const { lang, colors, motion } = useApp();
  const lift = useSharedValue(0);
  const animated = useAnimatedStyle(() => ({ transform: [{ translateY: -5 * lift.value }] }));
  const move = (value: number) => lift.set(motion ? withTiming(value, { duration: timing.fast }) : 0);

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={method.title[lang]}
      accessibilityHint={method.summary[lang]}
      onPress={() => router.push({ pathname: '/method/[id]', params: { id: method.id } })}
      onPressIn={() => move(1)}
      onPressOut={() => move(0)}
      style={({ pressed }) => ({
        flex: 1, alignItems: 'center', gap: space(3), paddingVertical: space(4), paddingHorizontal: space(2),
        borderRadius: radius.lg, backgroundColor: pressed ? colors.fillHover : colors.panel,
      })}
    >
      <Animated.View style={animated}><MethodBook method={method} /></Animated.View>
      <View style={{ gap: space(1), alignItems: 'center' }}>
        <Txt variant="label" style={{ textAlign: 'center' }}>{method.title[lang]}</Txt>
        <Txt variant="caption" style={{ textAlign: 'center' }}>{method.summary[lang]}</Txt>
      </View>
    </Pressable>
  );
}
