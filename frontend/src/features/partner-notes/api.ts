import { apiFetch } from '../../shared/api/client';
import type {
  PartnerBirthdayDto,
  PartnerNoteDto,
  PartnerNotesDto,
} from '../../shared/api/types';

export const partnerNotesQueryKey = ['partner-notes'] as const;

/** `GET /partner-notes`: the author's own notes and partner birthday. */
export function getPartnerNotes(): Promise<PartnerNotesDto> {
  return apiFetch<PartnerNotesDto>('/partner-notes');
}

/** `POST /partner-notes`. */
export function createPartnerNote(body: string): Promise<PartnerNoteDto> {
  return apiFetch<PartnerNoteDto>('/partner-notes', {
    method: 'POST',
    json: { body },
  });
}

/** `PATCH /partner-notes/{id}`. */
export function updatePartnerNote(
  id: string,
  body: string,
): Promise<PartnerNoteDto> {
  return apiFetch<PartnerNoteDto>(`/partner-notes/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    json: { body },
  });
}

/** `DELETE /partner-notes/{id}`. */
export function deletePartnerNote(id: string): Promise<void> {
  return apiFetch<void>(`/partner-notes/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

/** `PUT /partner-notes/birthday`. `year` is `null` when unknown. */
export function setPartnerBirthday(
  birthday: PartnerBirthdayDto,
): Promise<PartnerBirthdayDto> {
  return apiFetch<PartnerBirthdayDto>('/partner-notes/birthday', {
    method: 'PUT',
    json: birthday,
  });
}

/** `DELETE /partner-notes/birthday`. */
export function clearPartnerBirthday(): Promise<void> {
  return apiFetch<void>('/partner-notes/birthday', { method: 'DELETE' });
}
