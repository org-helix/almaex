import { Stack } from 'expo-router';
import { NotebookPen } from 'lucide-react-native';
import { useRef, useState } from 'react';
import { Keyboard, useWindowDimensions, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { NoteEditor, type NoteEditorHandle } from '../../../components/NoteEditor';
import { NoteSelection } from '../../../components/notes/NoteSelection';
import { Empty } from '../../../components/ui';
import { useApp } from '../../../lib/app';
import { useWide } from '../../../lib/layout';
import { headerStyle } from '../../../lib/nav';

export default function NotesLayout() {
  const { colors, t } = useApp();
  // Side by side only when the editor keeps a readable width (a tablet held sideways).
  const wideWindow = useWide();
  const wide = useWindowDimensions().width >= 1000 && wideWindow;
  const insets = useSafeAreaInsets();
  // The editor lives beside the folder stack so folder pushes and pops keep it mounted.
  const [noteId, setNoteId] = useState<string | null>(null);
  const editor = useRef<NoteEditorHandle>(null);
  const latestOpen = useRef(0);
  const removing = useRef(false);
  const [editorLocked, setEditorLocked] = useState(false);
  const [listHidden, setListHidden] = useState(false);

  const openNote = async (id: string) => {
    if (removing.current) return;
    const request = ++latestOpen.current;
    if (noteId === id) return;
    if ((await editor.current?.savePending()) === false || request !== latestOpen.current) return;
    setNoteId(id);
  };

  const removeNotes = async (includes: (id: string) => boolean, remove: () => Promise<unknown>) => {
    if (removing.current) return false;
    const removesOpenNote = noteId !== null && includes(noteId);
    removing.current = true;
    latestOpen.current += 1;
    try {
      if (removesOpenNote) {
        Keyboard.dismiss();
        setEditorLocked(true);
        if ((await editor.current?.savePending()) === false) return false;
      }
      await remove();
      if (removesOpenNote) setNoteId(null);
      return true;
    } finally {
      removing.current = false;
      setEditorLocked(false);
    }
  };

  return (
    <NoteSelection.Provider value={wide ? { noteId, openNote, removeNotes } : null}>
      <View style={{ flex: 1, flexDirection: 'row', backgroundColor: colors.canvas }}>
        {/* Hidden, not unmounted: the folder you were in is still there when the list comes back. */}
        <View style={wide ? { width: 340, display: listHidden && noteId ? 'none' : 'flex' } : { flex: 1 }}>
          <Stack screenOptions={{ ...headerStyle(colors, t.back), contentStyle: { backgroundColor: colors.canvas } }} />
        </View>
        {wide && (
          <View
            pointerEvents={editorLocked ? 'none' : 'auto'}
            style={{
              flex: 1, borderStartWidth: listHidden && noteId ? 0 : 1, borderStartColor: colors.hairline,
              paddingTop: insets.top, paddingBottom: insets.bottom,
            }}
          >
            {noteId ? (
              <NoteEditor
                key={noteId}
                id={noteId}
                embedded
                onOpenNote={openNote}
                listHidden={listHidden}
                onToggleList={() => setListHidden((hidden) => !hidden)}
                ref={editor}
              />
            ) : (
              <View style={{ flex: 1, justifyContent: 'center' }}>
                <Empty icon={NotebookPen} title={t.noNoteSelected} text={t.chooseNote} />
              </View>
            )}
          </View>
        )}
      </View>
    </NoteSelection.Provider>
  );
}
