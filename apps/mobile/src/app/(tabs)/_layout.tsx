import { Redirect, router, Tabs } from 'expo-router';
import { ArrowLeft, BookOpen, CalendarDays, CalendarSync, FileText, ListTodo, Settings, Waypoints, type LucideIcon } from 'lucide-react-native';
import { SideBar } from '../../components/nav/SideBar';
import { IconButton } from '../../components/ui';
import { View, type ColorValue } from 'react-native';
import { useApp } from '../../lib/app';
import { useWide } from '../../lib/layout';
import { headerStyle } from '../../lib/nav';
import { fonts } from '../../lib/theme';

const icon = (Icon: LucideIcon) =>
  function TabIcon({ color, size }: { color: ColorValue; size: number }) {
    return <Icon color={color as string} size={size} />;
  };

export default function TabsLayout() {
  const { colors, t, status, menuRight } = useApp();
  const wide = useWide();
  // Opened by a link or a reload: the start screen loads the session (or asks to sign in) first.
  if (status !== 'ready') return <Redirect href="/" />;
  // Phones keep five tabs (labels stay whole at 360 px): Settings move to a header button.
  const settingsButton = wide ? undefined : () => <IconButton icon={Settings} label={t.tabSettings} onPress={() => router.navigate('/settings')} />;
  return (
    <Tabs
      backBehavior="history"
      tabBar={wide ? (props) => <SideBar {...props} /> : undefined}
      screenOptions={{
        ...headerStyle(colors, t.back),
        tabBarStyle: { backgroundColor: colors.panel, borderTopWidth: 0 },
        tabBarLabelStyle: { fontFamily: fonts.medium, fontSize: 12, lineHeight: 16 },
        tabBarActiveTintColor: colors.accent,
        tabBarInactiveTintColor: colors.muted,
        tabBarPosition: wide ? (menuRight ? 'right' : 'left') : 'bottom',
        sceneStyle: { backgroundColor: colors.canvas },
        headerRight: settingsButton,
      }}
    >
      <Tabs.Screen
        name="notes"
        options={{ title: t.tabNotes, headerShown: false, tabBarIcon: icon(FileText) }}
        listeners={({ navigation }) => ({
          tabPress: (event) => {
            if (navigation.isFocused()) event.preventDefault();
          },
        })}
      />
      <Tabs.Screen name="graph" options={{ title: t.tabGraph, tabBarIcon: icon(Waypoints) }} />
      <Tabs.Screen
        name="planning"
        options={{
          title: t.tabPlanning,
          tabBarIcon: icon(CalendarDays),
          headerRight: () => (
            <View style={{ flexDirection: 'row' }}>
              <IconButton icon={CalendarSync} label={t.calendars} onPress={() => router.push('/calendars')} />
              {settingsButton?.()}
            </View>
          ),
        }}
      />
      <Tabs.Screen name="tasks" options={{ title: t.viewTasks, tabBarIcon: icon(ListTodo) }} />
      <Tabs.Screen name="systems" options={{ title: t.tabSystems, tabBarIcon: icon(BookOpen) }} />
      <Tabs.Screen
        name="settings"
        options={{ title: t.tabSettings, tabBarIcon: icon(Settings), headerRight: undefined, headerLeft: wide ? undefined : () => <IconButton icon={ArrowLeft} label={t.back} onPress={() => router.back()} />, tabBarItemStyle: wide ? undefined : { display: 'none' } }}
      />
    </Tabs>
  );
}
