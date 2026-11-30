import { apiFetch } from '../../shared/api/client';
import type { NotePromptKind, NotePromptsDto } from '../../shared/api/types';

export const notePromptsQueryKey = ['note-prompts'] as const;

/** `GET /note-prompts`: the signed-in user's pending questions. */
export function getNotePrompts(): Promise<NotePromptsDto> {
  return apiFetch<NotePromptsDto>('/note-prompts');
}

/**
 * `POST /note-prompts/{kind}/answer`. `accept: true` to `refresh`
 * permanently deletes the user's partner notes, partner birthday and
 * wishes, so the UI asks for a second confirmation first (P25).
 */
export function answerNotePrompt(
  kind: NotePromptKind,
  accept: boolean,
): Promise<void> {
  return apiFetch<void>(`/note-prompts/${kind}/answer`, {
    method: 'POST',
    json: { accept },
  });
}
