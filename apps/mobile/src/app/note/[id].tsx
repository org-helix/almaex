import { useLocalSearchParams } from 'expo-router';
import { NoteEditor } from '../../components/NoteEditor';

export default function NoteScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  return <NoteEditor key={id} id={id} />;
}
