import { blocksToMarkdown, newBlock, noteLinks, type Block, type Note, type NoteGraph } from '@helix-study/shared';
import { router, Stack } from 'expo-router';
import { FileText, ImagePlus, Link2, Maximize, Minimize, PanelLeftClose, PanelLeftOpen, Share as ShareIcon } from 'lucide-react-native';
import { useCallback, useEffect, useImperativeHandle, useRef, useState, type Ref } from 'react';
import {
  ActivityIndicator,
  AppState,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  Share,
  TextInput,
  View,
} from 'react-native';
import Animated, { useAnimatedStyle, withTiming } from 'react-native-reanimated';
import { BlockEditor } from './BlockEditor';
import { pickAndSendImage } from './NoteImage';
import { Button, ErrorText, IconButton, Txt } from './ui';
import { errorText, useApp } from '../lib/app';
import { dataCache } from '../lib/cache';
import { useWide } from '../lib/layout';
import { shareNotePdf } from '../lib/pdf';
import { radius, space, type } from '../lib/theme';

type Draft = { title: string; blocks: Block[] };
const SAVE_DELAY_MS = 800;
const CHECK_MS = 30_000;
const toDraft = (note: Note): Draft => ({
  title: note.title,
  blocks: note.blocks.length ? note.blocks : [newBlock()],
});

export type NoteEditorHandle = { savePending: () => Promise<boolean> };

/** Opens the last cached note and saves changes automatically when connected. */
export function NoteEditor({ id, embedded = false, onOpenNote, listHidden, onToggleList, ref }: {
  id: string;
  embedded?: boolean;
  onOpenNote?: (id: string) => Promise<void>;
  /** Beside the notes list: hides it to write across the whole width. */
  listHidden?: boolean;
  onToggleList?: () => void;
  ref?: Ref<NoteEditorHandle>;
}) {
  const { api, fetchRaw, t, colors, motion } = useApp();
  const wide = useWide();
  const [fullWidth, setFullWidth] = useState(false);
  const [viewportWidth, setViewportWidth] = useState(0);
  const contentWidth = viewportWidth || 760;
  const editorWidth = fullWidth ? contentWidth : Math.min(760, contentWidth);
  const editorSize = useAnimatedStyle(() => ({
    maxWidth: motion ? withTiming(editorWidth, { duration: 240 }) : editorWidth,
  }), [editorWidth, motion]);
  const notePath = `/api/notes/${id}`;
  const [draft, setDraft] = useState<Draft | null>(() => {
    const cached = dataCache.peek<Note>(notePath);
    return cached ? toDraft(cached) : null;
  });
  const [status, setStatus] = useState<'saved' | 'saving' | 'error'>('saved');
  const [error, setError] = useState('');
  const unsaved = useRef<Draft | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const queue = useRef(Promise.resolve(true));

  const edited = useRef(0);
  const load = useCallback(() => {
    const beforeLoad = edited.current;
    let current = true;
    api<Note>(notePath)
      .then((note) => {
        if (current && edited.current === beforeLoad) setDraft(toDraft(note));
      })
      .catch((e) => {
        if (current && !dataCache.peek<Note>(notePath)) setError(errorText(e, t));
      });
    return () => { current = false; };
  }, [api, notePath, t]);
  useEffect(load, [id]); // eslint-disable-line react-hooks/exhaustive-deps

  // The other notes' titles, suggested while writing a [[link]].
  const [titles, setTitles] = useState<string[]>([]);
  useEffect(() => {
    api<NoteGraph>('/api/notes/graph')
      .then((g) => setTitles(g.notes.filter((n) => n.id !== id && n.title).map((n) => n.title)))
      .catch(() => {});
  }, [api, id]);

  // Every 30 s, and on coming back to the app, while nothing is waiting to be saved: has
  // another device changed the note? Not more often: on the shared server each check counts.
  // shortcut: fetches the whole note each time, fine for text; a "changed since" route would
  // spare big drawings.
  const draftRef = useRef(draft);
  useEffect(() => {
    draftRef.current = draft;
  }, [draft]);
  useEffect(() => {
    const check = () => {
      if (!draftRef.current || unsaved.current || status !== 'saved' || AppState.currentState !== 'active') return;
      const beforeCheck = edited.current;
      api<Note>(`/api/notes/${id}`)
        .then((note) => {
          const local = draftRef.current;
          // Changed here meanwhile: the local text wins, and is saved over it.
          if (!local || unsaved.current || edited.current !== beforeCheck) return;
          const blocks = note.blocks.length ? note.blocks : [newBlock()];
          if (note.title === local.title && blocksToMarkdown(blocks) === blocksToMarkdown(local.blocks)
            && blocks.every((b, i) => JSON.stringify(b.imageLayout) === JSON.stringify(local.blocks[i]?.imageLayout))) return;
          // Block ids are made anew on each save: keep ours where we can, so the field being
          // edited keeps the keyboard.
          setDraft({ title: note.title, blocks: blocks.map((b, i) => ({ ...b, id: local.blocks[i]?.id ?? b.id })) });
        })
        .catch(() => {});
    };
    const timer = setInterval(check, CHECK_MS);
    const sub = AppState.addEventListener('change', (state) => state === 'active' && check());
    return () => {
      clearInterval(timer);
      sub.remove();
    };
  }, [api, id, status]);

  /** Sends the latest draft; saves run one after another, so the last one wins. */
  const flush = useCallback(() => {
    clearTimeout(timer.current);
    const changes = unsaved.current;
    if (!changes) return queue.current;
    const revision = edited.current;
    unsaved.current = null;
    setStatus('saving');
    queue.current = queue.current
      .then(() => api(`/api/notes/${id}`, 'PATCH', changes))
      .then(
        () => {
          if (edited.current === revision) setStatus('saved');
          return true;
        },
        () => {
          // A newer draft already contains these edits.
          if (edited.current !== revision) return true;
          unsaved.current = changes;
          setStatus('error');
          return false;
        },
      );
    return queue.current;
  }, [api, id]);

  // Save when leaving the note, and when the app goes to the background (it may be killed).
  const flushRef = useRef(flush);
  useEffect(() => {
    flushRef.current = flush;
  }, [flush]);
  useEffect(() => {
    const sub = AppState.addEventListener('change', (state) => state !== 'active' && flushRef.current());
    return () => {
      sub.remove();
      flushRef.current();
    };
  }, []);

  const update = (next: Draft) => {
    draftRef.current = next;
    setDraft(next);
    unsaved.current = next;
    edited.current += 1;
    setStatus('saving');
    clearTimeout(timer.current);
    timer.current = setTimeout(flush, SAVE_DELAY_MS);
  };

  const share = () =>
    draft &&
    Share.share({
      title: draft.title || t.untitled,
      message: (draft.title ? `# ${draft.title}\n\n` : '') + blocksToMarkdown(draft.blocks),
    });

  const openLink = (title: string) =>
    api<{ id: string }>(`/api/notes/by-title?title=${encodeURIComponent(title)}`)
      .then((note) => onOpenNote ? onOpenNote(note.id) : router.push(`/note/${note.id}`))
      .catch(() => setError(t.noNoteTitled(title)));

  const [busy, setBusy] = useState(false);
  const imageUpload = useRef<Promise<void> | null>(null);
  const addImage = () => {
    if (!draft || busy) return;
    setBusy(true);
    imageUpload.current = pickAndSendImage(fetchRaw, id, t.imageTooBig)
      .then((image) => {
        // Read again: the draft may have changed while the photo was sent.
        const now = draftRef.current;
        if (image && now) update({ ...now, blocks: [...now.blocks, newBlock('image', image), newBlock()] });
        setError('');
      })
      .catch((e) => setError(e instanceof Error && e.message === t.imageTooBig ? t.imageTooBig : errorText(e, t)))
      .finally(() => {
        imageUpload.current = null;
        setBusy(false);
      });
  };
  useImperativeHandle(ref, () => ({
    async savePending() {
      for (;;) {
        if (imageUpload.current) await imageUpload.current;
        const saving = flush();
        const saved = await saving;
        if (saving !== queue.current || imageUpload.current) continue;
        if (!saved || !unsaved.current) return saved;
      }
    },
  }), [flush]);
  const exportPdf = async () => {
    if (!draft || busy) return;
    setBusy(true);
    try {
      await shareNotePdf(draft.title || t.untitled, draft.blocks, fetchRaw);
    } catch (e) {
      setError(errorText(e, t));
    } finally {
      setBusy(false);
    }
  };
  const links = draft ? noteLinks(draft.blocks) : [];

  const statusText = { saved: t.saved, saving: t.saving, error: t.notSaved }[status];

  const actions = (
    <>
      {embedded && onToggleList && (
        <View style={{ flex: 1, flexDirection: 'row' }}>
          <IconButton icon={listHidden ? PanelLeftOpen : PanelLeftClose} label={listHidden ? t.showNoteList : t.hideNoteList} onPress={onToggleList} size={20} />
        </View>
      )}
      <Txt variant="caption" accessibilityLiveRegion="polite" color={status === 'error' ? colors.danger : colors.muted}>
        {draft ? statusText : ''}
      </Txt>
      {!embedded && (wide || fullWidth) ? (
        <IconButton
          icon={fullWidth ? Minimize : Maximize}
          label={fullWidth ? t.exitFullWidth : t.enterFullWidth}
          onPress={() => setFullWidth((value) => !value)}
          size={20}
        />
      ) : null}
      <IconButton icon={ImagePlus} label={t.insertImage} onPress={addImage} size={20} />
      <IconButton icon={FileText} label={t.exportPdf} onPress={exportPdf} size={20} />
      <IconButton icon={ShareIcon} label={t.share} onPress={share} size={20} />
    </>
  );

  return (
    <View style={{ flex: 1, backgroundColor: colors.canvas }}>
      {embedded ? (
        <View style={{
          flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'flex-end',
          gap: space(1), paddingHorizontal: space(3), paddingVertical: space(1),
          borderBottomWidth: 1, borderBottomColor: colors.hairline,
        }}>
          {actions}
        </View>
      ) : (
        <Stack.Screen
          options={{
            title: '',
            headerRight: () => (
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: space(2) }}>
                {actions}
              </View>
            ),
          }}
        />
      )}
      {!draft ? (
        <View style={{ flex: 1, justifyContent: 'center', padding: space(5), gap: space(4) }}>
          {error ? (
            <>
              <ErrorText>{error}</ErrorText>
              <Button
                label={t.retry}
                onPress={() => {
                  setError('');
                  load();
                }}
              />
            </>
          ) : (
            <ActivityIndicator color={colors.accent} />
          )}
        </View>
      ) : (
        <KeyboardAvoidingView
          style={{ flex: 1 }}
          behavior={Platform.OS === 'ios' ? 'padding' : undefined}
          keyboardVerticalOffset={embedded ? 0 : 100}
          onLayout={(event) => setViewportWidth(event.nativeEvent.layout.width)}
        >
          <ScrollView keyboardShouldPersistTaps="handled">
            <Animated.View
              style={[{
                paddingHorizontal: space(5),
                paddingBottom: space(10),
                width: '100%',
                alignSelf: 'center',
              }, editorSize]}
            >
              <TextInput
                accessibilityLabel={t.titlePlaceholder}
                value={draft.title}
                onChangeText={(title) => update({ ...draft, title })}
                placeholder={t.titlePlaceholder}
                placeholderTextColor={colors.muted}
                maxLength={200}
                multiline
                blurOnSubmit
                style={[type.display, { color: colors.text, paddingVertical: space(2), marginBottom: space(2) }]}
              />
              {error ? <ErrorText>{error}</ErrorText> : null}
              <BlockEditor blocks={draft.blocks} titles={titles} onChange={(blocks) => update({ ...draft, blocks })} />
              {links.length > 0 && (
                <View style={{ gap: space(2), marginTop: space(4) }}>
                  <Txt variant="caption" color={colors.muted}>
                    {t.linkedNotes}
                  </Txt>
                  <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: space(2) }}>
                    {links.map((title) => (
                      <Pressable
                        key={title}
                        accessibilityRole="link"
                        onPress={() => openLink(title)}
                        style={({ pressed }) => ({
                          flexDirection: 'row',
                          alignItems: 'center',
                          gap: space(1),
                          paddingHorizontal: space(3),
                          paddingVertical: space(1.5),
                          borderRadius: radius.full,
                          backgroundColor: pressed ? colors.fillHover : colors.fill,
                        })}
                      >
                        <Link2 size={14} color={colors.link} />
                        <Txt variant="label" color={colors.link}>
                          {title}
                        </Txt>
                      </Pressable>
                    ))}
                  </View>
                </View>
              )}
            </Animated.View>
          </ScrollView>
        </KeyboardAvoidingView>
      )}
    </View>
  );
}
