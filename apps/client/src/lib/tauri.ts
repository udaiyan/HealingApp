import { invoke } from "@tauri-apps/api/core";
import type {
    ConfirmResponse,
    HealerInfo,
    HistoryRow,
    ImportResponse,
    MessageResponse,
    ScreeningResponse,
    SettingsResponse,
    StartResponse,
    StepView,
    StopResponse,
} from "./types";

export async function getSettings(): Promise<SettingsResponse> {
    return invoke("get_settings");
}

export async function acceptTerms(regionId: string): Promise<void> {
    return invoke("accept_terms", { regionId });
}

export async function setRegion(regionId: string): Promise<void> {
    return invoke("set_region", { regionId });
}

export async function setModelPaths(embedderPath: string, chooserPath: string): Promise<void> {
    return invoke("set_model_paths", { embedderPath, chooserPath });
}

export async function pickModelFile(): Promise<string | null> {
    return invoke("pick_model_file");
}

export async function listHealers(): Promise<HealerInfo[]> {
    return invoke("list_healers");
}

export async function importPackDialog(): Promise<ImportResponse | null> {
    return invoke("import_pack_dialog");
}

export async function setActiveHealer(id: string): Promise<void> {
    return invoke("set_active_healer", { id });
}

export async function getActiveHealer(): Promise<HealerInfo | null> {
    return invoke("get_active_healer");
}

export async function startSession(): Promise<StartResponse> {
    return invoke("start_session");
}

export async function sendMessage(
    sessionId: string,
    text: string,
): Promise<MessageResponse> {
    return invoke("send_message", { sessionId, text });
}

export async function confirmMatch(
    sessionId: string,
    protocolId: string,
    yes: boolean,
): Promise<ConfirmResponse> {
    return invoke("confirm_match", { sessionId, protocolId, yes });
}

export async function answerScreening(
    sessionId: string,
    questionId: string,
    yes: boolean,
): Promise<ScreeningResponse> {
    return invoke("answer_screening", { sessionId, questionId, yes });
}

export async function getStep(
    sessionId: string,
    index: number,
): Promise<StepView> {
    return invoke("get_step", { sessionId, index });
}

export async function reportWorse(sessionId: string): Promise<StopResponse> {
    return invoke("report_worse", { sessionId });
}

export async function completeSession(sessionId: string): Promise<void> {
    return invoke("complete_session", { sessionId });
}

export async function listHistory(): Promise<HistoryRow[]> {
    return invoke("list_history");
}

export async function exportHistory(): Promise<string | null> {
    return invoke("export_history");
}

export async function deleteHistory(): Promise<void> {
    return invoke("delete_history");
}