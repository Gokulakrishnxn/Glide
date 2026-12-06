// Mirrors glide_core::events::SessionEvent (serde camelCase, tagged by `type`).
export type SessionEvent =
  | { type: "output"; blockId: number | null; data: string }
  | { type: "exited"; code: number | null };

export type SessionId = number;
