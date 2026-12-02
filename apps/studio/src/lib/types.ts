export interface ProtocolRow {
  id: string;
  title: string;
  summary: string;
  version: number;
  status: "draft" | "approved" | "retired";
  approved_at: string | null;
}

export interface DraftMediaInput {
  path: string;
  mime: string;
  caption: string;
  sha256: string;
}

export interface DraftStepInput {
  instruction: string;
  duration_seconds: number | null;
  caution: string | null;
  media: DraftMediaInput[];
}

export interface DraftScreeningInput {
  text: string;
  blocking_answer: boolean;
  blocked_message: string;
}

export interface SaveDraftInput {
  id: string | null;
  title: string;
  summary: string;
  symptom_phrases: string[];
  stop_advice: string;
  see_doctor: string;
  practices: string[];
  steps: DraftStepInput[];
  questions: string[];
  screening: DraftScreeningInput[];
}

export interface PickedMedia {
  path: string;
  mime: string;
  sha256: string;
}

export interface TryMatchRow {
  protocol_id: string;
  title: string;
  summary: string;
  score: number;
  best_phrase: string;
}

export interface TryMatchResult {
  urgent: string | null;
  matches: TryMatchRow[];
}

export interface PublishResponse {
  path: string;
  pack_version: number;
  file_count: number;
}

export interface BackupResponse {
  path: string;
  size_bytes: number;
}

export interface RestoreResponse {
  cancelled: boolean;
  path: string | null;
}