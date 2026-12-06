/** How notes and folders show in the Notes tab: swipeable rows, or cards in a grid. */
import type { NoteSummary } from '@helix-study/shared';
import { FileText, Pencil, Pin, Trash } from 'lucide-react-native';
import { useRef, type ComponentRef } from 'react';
import { Pressable, View } from 'react-native';
import Swipeable from 'react-native-gesture-handler/ReanimatedSwipeable';
import { useApp } from '../../lib/app';
import { radius, space } from '../../lib/theme';
import { ListRow, Txt } from '../ui';

export const shortDate = (iso: string, lang: string) => new Date(iso).toLocaleDateString(lang, { day: 'numeric', month: 'short' });

/** A note in the list. Swiping it left shows Edit and Delete. */
export function NoteRow({
  note,
  selected,
  onOpen,
  onEdit,
  onDelete,
}: {
  note: NoteSummary;
  selected?: boolean;
  onOpen: () => void;
  onEdit: () => void;
  onDelete: () => void;
}) {
  const { t, colors, lang } = useApp();
  const swipe = useRef<ComponentRef<typeof Swipeable>>(null);
  const action = (label: string, Icon: typeof Pencil, bg: string, fg: string, run: () => void) => (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={() => {
        swipe.current?.close();
        run();
      }}
      style={{ width: 84, marginLeft: space(1), borderRadius: radius.md, backgroundColor: bg, alignItems: 'center', justifyContent: 'center', gap: space(1) }}
    >
      <Icon size={20} color={fg} />
      <Txt variant="labelS" color={fg}>
        {label}
      </Txt>
    </Pressable>
  );
  const subtitle = [note.folderName, note.preview].filter(Boolean).join(' · ');
  return (
    <Swipeable
      ref={swipe}
      friction={1.6}
      rightThreshold={48}
      overshootRight={false}
      // The row is a translucent fill: an opaque base keeps the actions hidden until swiped.
      childrenContainerStyle={{ backgroundColor: selected ? colors.selected : colors.canvas, borderRadius: radius.md }}
      renderRightActions={() => (
        <View style={{ flexDirection: 'row' }}>
          {action(t.edit, Pencil, colors.fillHover, colors.text, onEdit)}
          {action(t.delete, Trash, colors.accent, colors.onAccent, onDelete)}
        </View>
      )}
    >
      <ListRow
        icon={note.pinned ? Pin : FileText}
        iconColor={note.pinned ? colors.accent : undefined}
        title={note.title || t.untitled}
        subtitle={subtitle || undefined}
        right={<Txt variant="caption">{shortDate(note.updatedAt, lang)}</Txt>}
        onPress={onOpen}
        onLongPress={onEdit}
      />
    </Swipeable>
  );
}

/** Compact title card for the notes grid. */
export function NoteCard({ note, selected, onOpen, onEdit }: { note: NoteSummary; selected?: boolean; onOpen: () => void; onEdit: () => void }) {
  const { t, colors } = useApp();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={note.title || t.untitled}
      accessibilityState={selected === undefined ? undefined : { selected }}
      onPress={onOpen}
      onLongPress={onEdit}
      style={({ pressed }) => ({
        flex: 1,
        minHeight: 88,
        padding: space(4),
        justifyContent: 'center',
        borderRadius: radius.lg,
        backgroundColor: selected ? colors.selected : pressed ? colors.fillHover : colors.panel,
      })}
    >
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: space(2) }}>
        <Txt variant="label" numberOfLines={2} style={{ flex: 1 }}>
          {note.title || t.untitled}
        </Txt>
        {note.pinned && <Pin size={14} color={colors.accent} />}
      </View>
    </Pressable>
  );
}
