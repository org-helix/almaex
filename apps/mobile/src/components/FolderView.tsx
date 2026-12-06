/**
 * The Notes tab: the subfolders and notes of one folder (`null`: the top level), or the
 * recent notes of every folder. As a list (swipe a note to edit or delete it) or a grid.
 */
import type { Folder, FolderContent, Note, NoteSummary, TrashedNote } from '@helix-study/shared';
import { router, Stack } from 'expo-router';
import { ChevronDown, ChevronRight, Clock, Folder as FolderIcon, FolderOpen, FolderPlus, LayoutGrid, List, NotebookPen, Plus, Settings, Trash } from 'lucide-react-native';
import { useCallback, useContext, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { Alert, Pressable, RefreshControl, View } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import Animated, { FadeIn, FadeOut, LinearTransition } from 'react-native-reanimated';
import { errorText, useApp, useExpandedFolders } from '../lib/app';
import { dataCache } from '../lib/cache';
import { useColumns, useWide } from '../lib/layout';
import { usePref } from '../lib/prefs';
import { useCachedApi } from '../lib/useCachedApi';
import { radius, space } from '../lib/theme';
import { NoteActionsSheet } from './notes/NoteActionsSheet';
import { NoteCard, NoteRow } from './notes/NoteItems';
import { NoteSelection } from './notes/NoteSelection';
import { Prompt, type PromptRequest } from './Prompt';
import { Toast, type ToastMessage } from './Toast';
import { Empty, ErrorText, Eyebrow, IconButton, Segmented, Txt } from './ui';

/** Hold a folder: let go where it is for its menu, or drag it onto another folder to move it. */
function FolderDrag({ children, onStart, onMove, onDrop, onMenu, onFinish }: {
  children: ReactNode;
  onStart: () => void;
  onMove: (x: number, y: number) => void;
  onDrop: (x: number, y: number) => void;
  onMenu: () => void;
  onFinish: () => void;
}) {
  const gesture = Gesture.Pan().activateAfterLongPress(350).runOnJS(true)
    .onStart(onStart)
    .onUpdate(({ absoluteX, absoluteY }) => onMove(absoluteX, absoluteY))
    .onEnd(({ absoluteX, absoluteY, translationX, translationY }) =>
      Math.hypot(translationX, translationY) < 12 ? onMenu() : onDrop(absoluteX, absoluteY))
    .onFinalize(onFinish);
  return <GestureDetector gesture={gesture}>{children}</GestureDetector>;
}

export function FolderView({ folderId }: { folderId: string | null }) {
  const { api, t, colors, lang, motion } = useApp();
  const { expanded, setExpanded } = useExpandedFolders();
  const [dragging, setDragging] = useState<string | null>(null);
  const [hover, setHover] = useState<{ id: string | null } | null>(null);
  const dropRows = useRef(new Map<string | null, ComponentRef<typeof View>>());
  const targets = useRef(new Map<string | null, { x: number; y: number; width: number; height: number }>());
  const selection = useContext(NoteSelection);
  const [view, setView] = usePref<'list' | 'grid'>('notes.view', 'list');
  const [mode, setMode] = useState<'folders' | 'recent'>('folders');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [prompt, setPrompt] = useState<PromptRequest | null>(null);
  const [editing, setEditing] = useState<NoteSummary | null>(null);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const root = folderId === null;
  const showRecent = root && mode === 'recent';
  const grid = view === 'grid';
  // Cards of at least 170 px; the rail of wide screens takes 108. Beside the editor, one.
  const fit = useColumns(170, 4, (useWide() ? 108 : 0) + space(8));
  const columns = selection ? 1 : fit;
  const { data: content, reload: reloadContent, error: contentError } = useCachedApi<FolderContent>(`/api/folders/${folderId ?? 'root'}`);
  const { data: recent, reload: reloadRecent, error: recentError } = useCachedApi<NoteSummary[]>(root ? '/api/notes/recent' : null);
  const { data: trash, reload: reloadTrash, error: trashError } = useCachedApi<TrashedNote[]>(root ? '/api/trash' : null);
  const { data: tree, reload: reloadTree, error: treeError } = useCachedApi<Folder[]>('/api/folders');
  const trashed = trash?.length ?? 0;
  const hideToast = useCallback(() => setToast(null), [setToast]);

  const load = useCallback(async () => {
    setError('');
    await Promise.all([reloadContent(), reloadRecent(), reloadTrash(), reloadTree()]);
  }, [reloadContent, reloadRecent, reloadTrash, reloadTree]);

  const refresh = async () => {
    setLoading(true);
    await load();
    setLoading(false);
  };

  const act = async (task: () => Promise<unknown>) => {
    try {
      await task();
    } catch (e) {
      setError(errorText(e, t));
    }
    load();
  };

  const openNote = (id: string) => selection ? selection.openNote(id) : router.push(`/note/${id}`);

  const newNote = () =>
    act(async () => {
      const note = await api<Note>('/api/notes', 'POST', { folderId });
      await openNote(note.id);
    });

  const newFolder = () =>
    setPrompt({ title: t.newFolder, onSubmit: (name) => act(() => api('/api/folders', 'POST', { name, parentId: folderId })) });

  const trashNote = (note: NoteSummary) => {
    setEditing(null);
    act(async () => {
      const remove = () => api(`/api/notes/${note.id}`, 'DELETE');
      if (selection) {
        if (!(await selection.removeNotes((id) => id === note.id, remove))) return;
      } else {
        await remove();
      }
      setToast({
        text: t.movedToTrash,
        action: { label: t.undo, run: () => act(() => api(`/api/notes/${note.id}/restore`, 'POST', {})) },
      });
    });
  };

  const folderMenu = (folder: Folder) =>
    Alert.alert(folder.name, undefined, [
      {
        text: t.rename,
        onPress: () =>
          setPrompt({
            title: t.rename,
            initial: folder.name,
            onSubmit: (v) => act(() => api(`/api/folders/${folder.id}`, 'PATCH', { name: v })),
          }),
      },
      {
        text: t.delete,
        style: 'destructive',
        onPress: () =>
          Alert.alert(t.deleteFolderConfirm(folder.name), undefined, [
            { text: t.cancel, style: 'cancel' },
            {
              text: t.delete,
              style: 'destructive',
              onPress: () =>
                act(async () => {
                  const remove = () => api(`/api/folders/${folder.id}`, 'DELETE');
                  if (selection) {
                    const includes = (id: string) => {
                      const note = dataCache.peek<Note>(`/api/notes/${id}`)
                        ?? items.find((item) => item.id === id);
                      let parent = note?.folderId;
                      while (parent) {
                        if (parent === folder.id) return true;
                        parent = folders.find((item) => item.id === parent)?.parentId;
                      }
                      return false;
                    };
                    if (!(await selection.removeNotes(includes, remove))) return;
                  } else {
                    await remove();
                  }
                }),
            },
          ]),
      },
      { text: t.cancel, style: 'cancel' },
    ]);

  const folders = tree ?? content?.folders ?? [];
  const visible: { folder: Folder; depth: number }[] = [];
  const visit = (parent: string | null, depth: number) => {
    for (const folder of folders) {
      if (folder.parentId !== parent) continue;
      visible.push({ folder, depth });
      if (expanded.has(folder.id)) visit(folder.id, depth + 1);
    }
  };
  visit(folderId, 0);

  const beginDrag = (id: string) => {
    setDragging(id);
    targets.current = new Map();
    const current = targets.current;
    for (const [target, row] of dropRows.current) {
      row.measureInWindow((x, y, width, height) => current.set(target, { x, y, width, height }));
    }
  };

  const targetAt = (source: string, x: number, y: number) => {
    for (const [id, row] of targets.current) {
      if (x >= row.x && x <= row.x + row.width && y >= row.y && y <= row.y + row.height && id !== source) {
        return { id };
      }
    }
    return null;
  };

  const drop = (source: string, x: number, y: number) => {
    const target = targetAt(source, x, y);
    if (!target || folders.find((folder) => folder.id === source)?.parentId === target.id) return;
    act(async () => {
      await api(`/api/folders/${source}`, 'PATCH', { parentId: target.id });
      if (target.id) setExpanded((prev) => new Set([...prev, target.id!]));
    });
  };
  const registerRow = (id: string | null, node: ComponentRef<typeof View> | null) => {
    if (node) dropRows.current.set(id, node);
    else dropRows.current.delete(id);
  };

  const items = (showRecent ? recent : content?.notes) ?? [];
  const loaded = showRecent ? recent !== null : content !== null;
  const render = ({ item: note }: { item: NoteSummary }) => {
    const props = {
      note,
      selected: selection ? selection.noteId === note.id : undefined,
      onOpen: () => openNote(note.id),
      onEdit: () => setEditing(note),
    };
    return (
      <Animated.View entering={motion ? FadeIn.duration(200) : undefined} style={{ flex: grid ? 1 / columns : undefined, padding: grid ? space(2) : 0 }}>
        {grid ? <NoteCard {...props} /> : <NoteRow {...props} onDelete={() => trashNote(note)} />}
      </Animated.View>
    );
  };

  return (
    <View style={{ flex: 1, backgroundColor: colors.canvas }}>
      <Stack.Screen
        options={{
          title: root ? t.tabNotes : (content?.folder?.name ?? ''),
          // A tab's first screen has nowhere to go back to (not to the sign-up screens).
          ...(root ? { headerBackVisible: false, headerLeft: () => null } : {}),
          headerRight: () => (
            <View style={{ flexDirection: 'row' }}>
              {root && <IconButton icon={Trash} label={t.trashCount(trashed)} onPress={() => router.push('/trash')} />}
              <IconButton icon={grid ? List : LayoutGrid} label={grid ? t.viewList : t.viewGrid} onPress={() => setView(grid ? 'list' : 'grid')} />
              <IconButton icon={FolderPlus} label={t.newFolder} onPress={newFolder} />
              <IconButton icon={Plus} label={t.newNote} onPress={newNote} color={colors.accent} />
              {/* Phones have no Settings tab: the same header button as the other tabs. */}
              {root && !selection && <IconButton icon={Settings} label={t.tabSettings} onPress={() => router.navigate('/settings')} />}
            </View>
          ),
        }}
      />
      <Animated.FlatList
        key={grid ? `grid-${columns}` : 'list'}
        data={items}
        numColumns={grid ? columns : 1}
        keyExtractor={(item) => item.id}
        keyboardShouldPersistTaps={selection ? 'handled' : undefined}
        scrollEnabled={dragging === null}
        columnWrapperStyle={grid && columns > 1 ? { alignItems: 'stretch' } : undefined}
        refreshControl={<RefreshControl refreshing={loading} onRefresh={refresh} tintColor={colors.accent} />}
        contentContainerStyle={{ padding: space(grid ? 2 : 4), gap: grid ? 0 : space(1), paddingBottom: space(24) }}
        ListHeaderComponent={
          <View style={{ gap: space(3), paddingBottom: space(2), paddingHorizontal: grid ? space(2) : 0 }}>
            {root && (
              <Segmented
                value={mode}
                onChange={setMode}
                options={[
                  { value: 'folders', label: t.showFolders },
                  { value: 'recent', label: t.recent },
                ]}
              />
            )}
            {!showRecent && visible.length > 0 && (
              <View style={{ gap: space(1) }}>
                {/* The section title is also where a folder is dropped to move it to the top level. */}
                <View ref={(node) => registerRow(null, node)} collapsable={false}
                  style={{ paddingHorizontal: space(2), paddingVertical: space(1.5), borderRadius: radius.md, backgroundColor: hover?.id === null ? colors.fillHover : undefined }}>
                  <Eyebrow>{root ? t.showFolders : lang === 'fr' ? 'Sous-dossiers' : 'Subfolders'}</Eyebrow>
                </View>
                {visible.map(({ folder, depth }) => {
                  const open = expanded.has(folder.id);
                  const children = folders.some((child) => child.parentId === folder.id);
                  const toggle = () => setExpanded((prev) => {
                    const next = new Set(prev);
                    if (next.has(folder.id)) next.delete(folder.id);
                    else next.add(folder.id);
                    return next;
                  });
                  return (
                    <Animated.View key={folder.id} layout={motion ? LinearTransition.duration(180) : undefined}
                      entering={motion ? FadeIn.duration(180) : undefined}
                      exiting={motion ? FadeOut.duration(120) : undefined}
                      style={{ opacity: dragging === folder.id ? 0.55 : 1 }}>
                      <FolderDrag
                        onStart={() => beginDrag(folder.id)}
                        onMove={(x, y) => {
                          const target = targetAt(folder.id, x, y);
                          setHover((prev) => prev?.id === target?.id ? prev : target);
                        }}
                        onDrop={(x, y) => drop(folder.id, x, y)}
                        onMenu={() => folderMenu(folder)}
                        onFinish={() => {
                          setDragging(null);
                          setHover(null);
                        }}
                      >
                        <Pressable
                          ref={(node) => registerRow(folder.id, node)}
                          collapsable={false}
                          accessibilityRole="button"
                          accessibilityLabel={folder.name}
                          accessibilityHint={t.folderHoldHint}
                          accessibilityActions={[{ name: 'activate' }, { name: 'longpress', label: t.folderActions }]}
                          onAccessibilityAction={(e) => (e.nativeEvent.actionName === 'longpress' ? folderMenu(folder) : router.push(`/notes/${folder.id}`))}
                          onPress={() => router.push(`/notes/${folder.id}`)}
                          // Holding belongs to FolderDrag (menu or move): it must not also open the folder.
                          onLongPress={() => {}}
                          delayLongPress={350}
                          style={({ pressed }) => ({
                            flexDirection: 'row',
                            alignItems: 'center',
                            minHeight: 44,
                            paddingStart: Math.min(depth, 8) * space(4),
                            paddingEnd: space(3),
                            borderRadius: radius.md,
                            backgroundColor: hover?.id === folder.id ? colors.fillHover : pressed ? colors.fill : 'transparent',
                          })}
                        >
                          {/* Same width with or without children, so the names line up. */}
                          {children ? (
                            <Pressable
                              accessibilityRole="button"
                              accessibilityLabel={open ? t.collapseFolder : t.expandFolder}
                              onPress={toggle}
                              hitSlop={6}
                              style={{ width: 32, height: 44, alignItems: 'center', justifyContent: 'center' }}
                            >
                              {open ? <ChevronDown size={18} color={colors.muted} /> : <ChevronRight size={18} color={colors.muted} />}
                            </Pressable>
                          ) : (
                            <View style={{ width: 32 }} />
                          )}
                          {open ? <FolderOpen size={20} color={colors.accent} /> : <FolderIcon size={20} color={colors.accent} />}
                          <Txt numberOfLines={1} style={{ flex: 1, marginStart: space(3) }}>{folder.name}</Txt>
                        </Pressable>
                      </FolderDrag>
                    </Animated.View>
                  );
                })}
              </View>
            )}
            <ErrorText>{error || contentError || recentError || trashError || treeError}</ErrorText>
          </View>
        }
        ListEmptyComponent={
          loaded && (showRecent || visible.length === 0) ? <Empty icon={showRecent ? Clock : NotebookPen} title={showRecent ? t.recent : t.tabNotes} text={showRecent ? t.emptyRecent : t.emptyFolder} /> : undefined
        }
        renderItem={render}
      />
      <NoteActionsSheet
        note={editing}
        onClose={() => setEditing(null)}
        onDelete={trashNote}
        onChanged={() => {
          setEditing(null);
          load();
        }}
      />
      <Prompt request={prompt} onClose={() => setPrompt(null)} />
      <Toast message={toast} onHide={hideToast} />
    </View>
  );
}
