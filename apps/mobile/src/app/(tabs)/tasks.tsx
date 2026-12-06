import type { Goal, Task } from '@helix-study/shared';
import { useState } from 'react';
import { useWindowDimensions, View } from 'react-native';
import { GoalsView } from '../../components/planning/GoalsView';
import { TasksView } from '../../components/planning/TasksView';
import { ErrorText, Heading, Segmented } from '../../components/ui';
import { useApp } from '../../lib/app';
import { useWide } from '../../lib/layout';
import { useCachedApi } from '../../lib/useCachedApi';
import { space } from '../../lib/theme';

type View_ = 'tasks' | 'goals';

/** Tasks and the goals they serve. */
export default function Tasks() {
  const { t, colors } = useApp();
  const [view, setView] = useState<View_>('tasks');
  const tasksQuery = useCachedApi<Task[]>('/api/tasks');
  const goalsQuery = useCachedApi<Goal[]>('/api/goals');
  const tasks = tasksQuery.data ?? [];
  const goals = goalsQuery.data ?? [];
  const reload = () => Promise.all([tasksQuery.reload(), goalsQuery.reload()]);
  // Room for two readable columns (a tablet held sideways): tasks and goals side by side.
  const wide = useWide();
  const both = useWindowDimensions().width >= 1000 && wide;

  if (both)
    return (
      <View style={{ flex: 1, flexDirection: 'row', backgroundColor: colors.canvas }}>
        {[
          { key: 'tasks', label: t.viewTasks, body: <TasksView tasks={tasks} goals={goals} reload={reload} /> },
          { key: 'goals', label: t.viewGoals, body: <GoalsView goals={goals} tasks={tasks} reload={reload} /> },
        ].map((col) => (
          <View key={col.key} style={{ flex: 1 }}>
            <View style={{ paddingHorizontal: space(4), paddingTop: space(2) }}>
              <Heading>{col.label}</Heading>
              {col.key === 'tasks' && <ErrorText>{tasksQuery.error || goalsQuery.error}</ErrorText>}
            </View>
            {col.body}
          </View>
        ))}
      </View>
    );

  return (
    <View style={{ flex: 1, backgroundColor: colors.canvas }}>
      <View style={{ paddingHorizontal: space(4), paddingTop: space(2), paddingBottom: space(2), width: '100%', maxWidth: 720, alignSelf: 'center' }}>
        <Segmented
          value={view}
          onChange={setView}
          options={[
            { value: 'tasks', label: t.viewTasks },
            { value: 'goals', label: t.viewGoals },
          ]}
        />
        <ErrorText>{tasksQuery.error || goalsQuery.error}</ErrorText>
      </View>
      {view === 'tasks' && <TasksView tasks={tasks} goals={goals} reload={reload} />}
      {view === 'goals' && <GoalsView goals={goals} tasks={tasks} reload={reload} />}
    </View>
  );
}
