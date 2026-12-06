import { createContext } from 'react';

export const NoteSelection = createContext<{
  noteId: string | null;
  openNote: (id: string) => Promise<void>;
  removeNotes: (includes: (id: string) => boolean, remove: () => Promise<unknown>) => Promise<boolean>;
} | null>(null);
