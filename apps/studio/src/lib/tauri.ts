import { invoke } from "@tauri-apps/api/core";
import type { PickedMedia, ProtocolRow, SaveDraftInput } from "./types";

export async function unlock(password: string): Promise<{ first_time: boolean }> {
  return invoke("unlock", { password });
}

export async function listProtocols(): Promise<ProtocolRow[]> {
  return invoke("list_protocols");
}

export async function getProtocol(id: string): Promise<any> {
  return invoke("get_protocol", { id });
}

export async function saveDraft(input: SaveDraftInput): Promise<string> {
  return invoke("save_draft", { input });
}

export async function pickMedia(): Promise<PickedMedia | null> {
  return invoke("pick_media");
}

export async function approveProtocol(id: string): Promise<void> {
  return invoke("approve_protocol", { id });
}

export async function retireProtocol(id: string): Promise<void> {
  return invoke("retire_protocol", { id });
}