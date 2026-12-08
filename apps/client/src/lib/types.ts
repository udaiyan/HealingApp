export interface SettingsResponse {
    region_id: string;
    terms_accepted: boolean;
    active_healer_id: string | null;
    has_healers: boolean;
    embedder_path: string | null;
    chooser_path: string | null;
}

export interface HealerInfo {
    id: string;
    name: string;
    pack_version: number;
    protocol_count: number;
    public_key_b64: string;
}

export interface ImportResponse {
    healer_id: string;
    healer_name: string;
    pack_version: number;
    protocol_count: number;
    replaced_existing: boolean;
}

export interface StartResponse {
    session_id: string;
    healer_id: string;
    healer_name: string;
}

export interface RegionInfo {
    id: string;
    name: string;
    emergency: string;
    urgent: string;
    crisis: string;
}

export interface MatchRow {
    protocol_id: string;
    title: string;
    summary: string;
    score: number;
}

export interface MessageResponse {
    kind: "match" | "no_match" | "urgent";
    urgent_message: string | null;
    region: RegionInfo | null;
    matches: MatchRow[] | null;
}

export interface ScreeningPrompt {
    question_id: string;
    text: string;
}

export interface ConfirmResponse {
    kind: "screening" | "ready_to_view" | "no_match";
    screening_question: ScreeningPrompt | null;
    blocked_message: string | null;
}

export interface ScreeningResponse {
    kind: "next" | "blocked" | "ready_to_view";
    screening_question: ScreeningPrompt | null;
    blocked_message: string | null;
}

export interface MediaView {
    abs_path: string;
    mime: string;
    caption: string;
}

export interface StepView {
    position: number;
    total: number;
    instruction: string;
    caution: string | null;
    duration_seconds: number | null;
    media: MediaView[];
}

export interface StopResponse {
    stop_advice: string;
    see_doctor: string;
    region: RegionInfo;
}

export interface HistoryRow {
    id: string;
    started_at: string;
    ended_at: string | null;
    healer_name: string | null;
    protocol_title: string | null;
    outcome: string;
    client_text_preview: string;
}