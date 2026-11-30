export interface ProtocolRow {
  id: string;
  title: string;
  summary: string;
  version: number;
  status: "draft" | "approved" | "retired";
  approved_at: string | null;
}

export interface DraftStepInput {
  instruction: string;
  duration_seconds: number | null;
  caution: string | null;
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